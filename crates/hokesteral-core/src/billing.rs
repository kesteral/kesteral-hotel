//! Folio, Rechnungsfenster, Rechnungsanweisungen, Rechnungen, Express- und Gruppenrechnungen, Tagesabschluss.

use crate::db::*;
use crate::model::*;
use chrono::{Duration, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension};

/// Eingabe für eine Folio-Buchung (Buchen-Maske).
#[derive(Debug, Clone, Default)]
pub struct PostingInput {
    pub reservation_id: i64,
    pub date: NaiveDate,
    pub kind: String,
    pub text: String,
    pub qty: i64,
    pub unit_cents: i64,
    pub vat: i64,
    /// Rechnungsfenster; None = nach Rechnungsanweisung.
    pub window: Option<i64>,
    pub department: String,
    pub article_id: Option<i64>,
    pub extra_text: String,
}

impl Db {
    // ------------------------------------------------ Rechnungsfenster und -anweisungen

    /// Empfänger eines Rechnungsfensters: Adresskartei (guest_id) oder freier Text.
    pub fn set_billing_window(&self, res_id: i64, window: i64, guest_id: Option<i64>, recipient: &str, note: &str) -> Result<()> {
        if !(1..=3).contains(&window) {
            return invalid("Rechnungsfenster muss 1, 2 oder 3 sein");
        }
        self.conn.execute(
            "INSERT INTO billing_windows(reservation_id,window,guest_id,recipient,note) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(reservation_id,window) DO UPDATE SET guest_id=?3,recipient=?4,note=?5",
            params![res_id, window, guest_id, recipient, note],
        )?;
        Ok(())
    }
    pub fn billing_windows(&self, res_id: i64) -> Result<Vec<BillingWindow>> {
        let mut s = self.conn.prepare("SELECT window,guest_id,recipient,note FROM billing_windows WHERE reservation_id=? ORDER BY window")?;
        let v = s
            .query_map([res_id], |r| Ok(BillingWindow { window: r.get(0)?, guest_id: r.get(1)?, recipient: r.get(2)?, note: r.get(3)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Rechnungsanweisung: Buchungsart (lodging, breakfast, citytax, extra) oder Abteilung („dep:GAS“) → Fenster.
    pub fn set_billing_rule(&self, res_id: i64, kind: &str, window: i64) -> Result<()> {
        if !(1..=3).contains(&window) {
            return invalid("Rechnungsfenster muss 1, 2 oder 3 sein");
        }
        if window == 1 {
            self.conn.execute("DELETE FROM billing_rules WHERE reservation_id=? AND kind=?", params![res_id, kind])?;
        } else {
            self.conn.execute(
                "INSERT INTO billing_rules(reservation_id,kind,window) VALUES(?1,?2,?3)
                 ON CONFLICT(reservation_id,kind) DO UPDATE SET window=?3",
                params![res_id, kind, window],
            )?;
        }
        Ok(())
    }
    pub fn billing_rules(&self, res_id: i64) -> Result<Vec<(String, i64)>> {
        let mut s = self.conn.prepare("SELECT kind,window FROM billing_rules WHERE reservation_id=? ORDER BY kind")?;
        let v = s.query_map([res_id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    fn route(&self, res_id: i64, kind: &str, department: &str) -> Result<i64> {
        let rule = |k: &str| -> Result<Option<i64>> {
            Ok(self
                .conn
                .query_row("SELECT window FROM billing_rules WHERE reservation_id=? AND kind=?", params![res_id, k], |r| r.get(0))
                .optional()?)
        };
        if !department.is_empty() {
            if let Some(w) = rule(&format!("dep:{department}"))? {
                return Ok(w);
            }
        }
        Ok(rule(kind)?.unwrap_or(1))
    }

    /// Text des Rechnungsempfängers für ein Fenster (Firma/Besteller oder Gast).
    pub fn recipient_text(&self, res_id: i64, window: i64) -> Result<String> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        let bw = self.billing_windows(res_id)?.into_iter().find(|b| b.window == window);
        if let Some(b) = &bw {
            if !b.recipient.trim().is_empty() {
                return Ok(b.recipient.trim().to_string());
            }
        }
        let gid = bw.and_then(|b| b.guest_id).unwrap_or(r.guest_id);
        Ok(self.guest(gid)?.map(|g| address_block(&g)).unwrap_or_default())
    }

    // ------------------------------------------------ Folio

    pub fn postings(&self, res_id: i64) -> Result<Vec<Posting>> {
        let mut s = self.conn.prepare(&format!("SELECT {POST_COLS} FROM postings WHERE reservation_id=? ORDER BY date, id"))?;
        let v = s.query_map([res_id], map_posting)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn posting(&self, id: i64) -> Result<Option<Posting>> {
        Ok(self.conn.query_row(&format!("SELECT {POST_COLS} FROM postings WHERE id=?"), [id], map_posting).optional()?)
    }

    /// Einfache Buchung (Fenster nach Rechnungsanweisung).
    pub fn add_posting(&self, res_id: i64, date: NaiveDate, kind: &str, text: &str, qty: i64, unit: i64, vat: i64) -> Result<i64> {
        self.book(&PostingInput {
            reservation_id: res_id,
            date,
            kind: kind.into(),
            text: text.into(),
            qty,
            unit_cents: unit,
            vat,
            ..Default::default()
        })
    }

    /// Buchen-Maske: Abteilung, Artikel, Menge, Preis, eigener Text, Zusatztext, Fenster.
    pub fn book(&self, p: &PostingInput) -> Result<i64> {
        let r = self.reservation(p.reservation_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        if r.status == Status::Cancelled {
            return invalid("Reservierung ist storniert");
        }
        if p.kind != "payment" && r.status == Status::CheckedOut {
            return invalid("Reservierung ist abgeschlossen");
        }
        if p.text.trim().is_empty() {
            return invalid("Buchungstext fehlt");
        }
        if p.qty == 0 {
            return invalid("Menge darf nicht 0 sein");
        }
        if ![0, VAT_FOOD, VAT_LODGING, VAT_STANDARD].contains(&p.vat) {
            return invalid("Unbekannter Steuersatz");
        }
        let window = match p.window {
            Some(w) if (1..=3).contains(&w) => w,
            Some(_) => return invalid("Rechnungsfenster muss 1, 2 oder 3 sein"),
            None => self.route(p.reservation_id, &p.kind, &p.department)?,
        };
        self.conn.execute(
            "INSERT INTO postings(reservation_id,date,kind,text,qty,unit_cents,vat,window,department,article_id,extra_text)
             VALUES(?,?,?,?,?,?,?,?,?,?,?)",
            params![
                p.reservation_id, p.date.to_string(), p.kind, p.text.trim(), p.qty, p.unit_cents, p.vat, window, p.department,
                p.article_id, p.extra_text
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        if let Some(a) = p.article_id {
            self.conn.execute("UPDATE articles SET stock=stock-? WHERE id=? AND track_stock=1", params![p.qty, a])?;
        }
        self.log_res("Buchung", &format!("{} {}", p.text.trim(), euro(p.qty * p.unit_cents)), Some(p.reservation_id));
        Ok(id)
    }

    /// Artikel buchen (Preis/Steuer/Abteilung aus dem Artikelstamm, Preis überschreibbar).
    pub fn book_article(&self, res_id: i64, date: NaiveDate, article_id: i64, qty: i64, price: Option<i64>, extra_text: &str) -> Result<i64> {
        let a = self.article(article_id)?.ok_or_else(|| Error::Invalid("Artikel nicht gefunden".into()))?;
        let parts = self.article_parts(article_id)?;
        if !parts.is_empty() {
            // Business-Paket: Pauschalpreis wird anteilig auf die Einzelartikel (mit deren MwSt) verteilt.
            let base: i64 = parts.iter().map(|p| p.1).sum();
            let price = price.unwrap_or(a.price_cents);
            let mut first = 0;
            let mut rest = price;
            for (i, (part, share)) in parts.iter().enumerate() {
                let pa = self.article(*part)?.ok_or_else(|| Error::Invalid("Paketbestandteil fehlt".into()))?;
                let unit = if i + 1 == parts.len() { rest } else if base == 0 { 0 } else { share * price / base };
                rest -= unit;
                let id = self.book(&PostingInput {
                    reservation_id: res_id,
                    date,
                    kind: "extra".into(),
                    text: format!("{}: {}", a.name, pa.name),
                    qty,
                    unit_cents: unit,
                    vat: pa.vat,
                    window: None,
                    department: pa.department.clone(),
                    article_id: Some(pa.id),
                    extra_text: extra_text.into(),
                })?;
                if i == 0 {
                    first = id;
                }
            }
            return Ok(first);
        }
        self.book(&PostingInput {
            reservation_id: res_id,
            date,
            kind: "extra".into(),
            text: a.name.clone(),
            qty,
            unit_cents: price.unwrap_or(a.price_cents),
            vat: a.vat,
            window: None,
            department: a.department.clone(),
            article_id: Some(a.id),
            extra_text: extra_text.into(),
        })
    }

    /// Zahlung oder Anzahlung buchen (`cents` > 0 = Eingang, < 0 = Rückzahlung) auf Fenster 1.
    pub fn add_payment(&self, res_id: i64, date: NaiveDate, method: &str, cents: i64) -> Result<i64> {
        self.add_payment_window(res_id, date, method, cents, 1)
    }
    pub fn add_payment_window(&self, res_id: i64, date: NaiveDate, method: &str, cents: i64, window: i64) -> Result<i64> {
        if cents == 0 {
            return invalid("Betrag darf nicht 0 sein");
        }
        let text = if cents > 0 { format!("Zahlung {method}") } else { format!("Rückzahlung {method}") };
        let id = self.book(&PostingInput {
            reservation_id: res_id,
            date,
            kind: "payment".into(),
            text,
            qty: 1,
            unit_cents: -cents,
            vat: 0,
            window: Some(window),
            ..Default::default()
        })?;
        if self.pay_method_kind(method)? == "cash" {
            self.cash_entry(date, "in", &format!("Res. {res_id}: {method}"), cents)?;
        }
        Ok(id)
    }

    /// Prozentualer Nachlass auf offene Positionen eines Fensters (je Steuersatz gegengebucht).
    pub fn add_discount(&self, res_id: i64, window: i64, pct: f64, text: &str, date: NaiveDate) -> Result<i64> {
        if !(0.0..=100.0).contains(&pct) || pct == 0.0 {
            return invalid("Nachlass muss zwischen 0 und 100 % liegen");
        }
        let open: Vec<Posting> = self
            .postings(res_id)?
            .into_iter()
            .filter(|p| p.invoice_id.is_none() && p.kind != "payment" && p.kind != "citytax" && p.window == window)
            .collect();
        let t = totals(&open);
        let mut n = 0;
        for l in t.vat_lines.iter().filter(|l| l.gross != 0) {
            let amount = ((l.gross as f64) * pct / 100.0).round() as i64;
            if amount == 0 {
                continue;
            }
            self.book(&PostingInput {
                reservation_id: res_id,
                date,
                kind: "extra".into(),
                text: format!("{} {pct:.1} % ({} %)", if text.is_empty() { "Nachlass" } else { text }, l.rate).replace(".0 %", " %"),
                qty: 1,
                unit_cents: -amount,
                vat: l.rate,
                window: Some(window),
                ..Default::default()
            })?;
            n += 1;
        }
        if n == 0 {
            return invalid("Keine offenen Positionen für einen Nachlass");
        }
        Ok(n)
    }

    /// Bucht Logis (Preisplaner beachtet), Frühstück und Kurtaxe für alle Nächte bis einschließlich `through`. Idempotent.
    pub fn post_lodging(&self, res_id: i64, through: NaiveDate) -> Result<usize> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        let hotel = self.hotel()?;
        let existing = self.postings(res_id)?;
        let steps = self.price_steps(res_id)?;
        let extras = self.res_extras(res_id)?;
        let mut added = 0;
        let mut day = r.arrival;
        while day < r.departure && day <= through {
            let has = |k: &str, t: &str| existing.iter().any(|p| p.kind == k && p.date == day && (t.is_empty() || p.text == t));
            if !has("lodging", "") {
                let rate = steps.iter().filter(|s| s.from <= day).last().map(|s| s.rate_cents).unwrap_or(r.rate_cents);
                self.add_posting(res_id, day, "lodging", "Logis", 1, rate, VAT_LODGING)?;
                added += 1;
            }
            if r.breakfast && !has("breakfast", "") {
                self.add_posting(res_id, day, "breakfast", "Frühstück", r.adults, hotel.breakfast_cents, VAT_FOOD)?;
                added += 1;
            }
            if hotel.city_tax_cents > 0 && !r.tax_exempt && !has("citytax", "") {
                self.add_posting(res_id, day, "citytax", "Kurtaxe", r.adults, hotel.city_tax_cents, 0)?;
                added += 1;
            }
            if let Some(pct) = self.lodging_tax_pct()? {
                if !r.tax_exempt && !has("lodgingtax", "") {
                    let rate = steps.iter().filter(|s| s.from <= day).last().map(|s| s.rate_cents).unwrap_or(r.rate_cents);
                    let amt = ((rate as f64) * pct / 100.0).round() as i64;
                    if amt > 0 {
                        self.add_posting(res_id, day, "lodgingtax", "Beherbergungsabgabe", 1, amt, 0)?;
                        added += 1;
                    }
                }
            }
            for x in &extras {
                let due = x.daily || day == r.arrival;
                let marker = format!("{} ", x.text);
                if due && !existing.iter().any(|p| p.kind == "package" && p.date == day && p.text.starts_with(&marker)) {
                    self.book(&PostingInput {
                        reservation_id: res_id,
                        date: day,
                        kind: "package".into(),
                        text: format!("{} (Zusatzleistung)", x.text),
                        qty: x.qty,
                        unit_cents: x.unit_cents,
                        vat: x.vat,
                        ..Default::default()
                    })?;
                    added += 1;
                }
            }
            day += Duration::days(1);
        }
        Ok(added)
    }

    /// Verwirft offene Auto-Buchungen und bucht sie mit den aktuellen Daten neu.
    pub(crate) fn refresh_auto_postings(&self, res_id: i64, today: NaiveDate) -> Result<()> {
        self.conn.execute(
            "DELETE FROM postings WHERE reservation_id=? AND invoice_id IS NULL AND kind IN ('lodging','breakfast','citytax','lodgingtax','package')",
            [res_id],
        )?;
        self.post_lodging(res_id, today)?;
        Ok(())
    }

    /// Storno per Gegenbuchung (nichts wird gelöscht). Ein Stornogrund ist Pflicht.
    pub fn reverse_posting(&self, posting_id: i64, reason: &str) -> Result<i64> {
        if reason.trim().is_empty() {
            return invalid("Bitte einen Stornogrund angeben");
        }
        let p = self.posting(posting_id)?.ok_or_else(|| Error::Invalid("Buchung nicht gefunden".into()))?;
        if p.invoice_id.is_some() {
            return invalid("Buchung steht bereits auf einer Rechnung. Bitte die Rechnung stornieren");
        }
        if p.text.starts_with("Storno:") {
            return invalid("Eine Stornobuchung kann nicht erneut storniert werden");
        }
        let reversed: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM postings WHERE reservation_id=? AND text=? AND invoice_id IS NULL",
            params![p.reservation_id, format!("Storno: {}", p.text)],
            |r| r.get(0),
        )?;
        let originals: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM postings WHERE reservation_id=? AND text=? AND invoice_id IS NULL AND unit_cents=?",
            params![p.reservation_id, p.text, p.unit_cents],
            |r| r.get(0),
        )?;
        if reversed >= originals {
            return invalid("Buchung wurde bereits storniert");
        }
        if let Some(a) = p.article_id {
            self.conn.execute("UPDATE articles SET stock=stock+? WHERE id=? AND track_stock=1", params![p.qty, a])?;
        }
        let id = self.book(&PostingInput {
            reservation_id: p.reservation_id,
            date: p.date,
            kind: p.kind.clone(),
            text: format!("Storno: {}", p.text),
            qty: p.qty,
            unit_cents: -p.unit_cents,
            vat: p.vat,
            window: Some(p.window),
            department: p.department.clone(),
            article_id: None,
            extra_text: format!("Grund: {}", reason.trim()),
        })?;
        Ok(id)
    }

    /// Umbuchen: offene Buchung in ein anderes Fenster oder auf eine andere Reservierung (Zimmer).
    pub fn move_posting(&self, posting_id: i64, to_res: i64, to_window: i64) -> Result<()> {
        if !(1..=3).contains(&to_window) {
            return invalid("Rechnungsfenster muss 1, 2 oder 3 sein");
        }
        let p = self.posting(posting_id)?.ok_or_else(|| Error::Invalid("Buchung nicht gefunden".into()))?;
        if p.invoice_id.is_some() {
            return invalid("Abgerechnete Buchungen können nicht umgebucht werden");
        }
        let target = self.reservation(to_res)?.ok_or_else(|| Error::Invalid("Ziel-Reservierung nicht gefunden".into()))?;
        if !matches!(target.status, Status::CheckedIn | Status::Definite | Status::Option | Status::Tentative) {
            return invalid("Auf diese Reservierung kann nicht gebucht werden");
        }
        if to_res != p.reservation_id && matches!(p.kind.as_str(), "lodging" | "breakfast" | "citytax" | "lodgingtax") {
            return invalid("Automatische Buchungen bleiben beim Zimmer. Bitte nur ins andere Fenster umbuchen");
        }
        self.conn.execute("UPDATE postings SET reservation_id=?, window=? WHERE id=?", params![to_res, to_window, posting_id])?;
        self.log_res("Umbuchung", &format!("Buchung {posting_id} → Res. {to_res} Fenster {to_window}"), Some(p.reservation_id));
        Ok(())
    }

    /// Buchungssplittung: teilt eine offene Buchung in zwei (Menge oder Betrag).
    pub fn split_posting(&self, posting_id: i64, part_cents: i64, to_window: i64) -> Result<i64> {
        let p = self.posting(posting_id)?.ok_or_else(|| Error::Invalid("Buchung nicht gefunden".into()))?;
        if p.invoice_id.is_some() {
            return invalid("Abgerechnete Buchungen können nicht geteilt werden");
        }
        let total = p.total_cents();
        if part_cents == 0 || part_cents.abs() >= total.abs() || part_cents.signum() != total.signum() {
            return invalid("Teilbetrag muss zwischen 0 und dem Buchungsbetrag liegen");
        }
        let tx = self.conn.unchecked_transaction()?;
        tx.execute("UPDATE postings SET qty=1, unit_cents=? WHERE id=?", params![total - part_cents, posting_id])?;
        tx.execute(
            "INSERT INTO postings(reservation_id,date,kind,text,qty,unit_cents,vat,window,department,article_id,extra_text)
             VALUES(?,?,?,?,1,?,?,?,?,?,?)",
            params![p.reservation_id, p.date.to_string(), p.kind, p.text, part_cents, p.vat, to_window, p.department, p.article_id, "Teilbetrag"],
        )?;
        let id = tx.last_insert_rowid();
        tx.commit()?;
        self.log_res("Splittung", &format!("Buchung {posting_id}: {} → Fenster {to_window}", euro(part_cents)), Some(p.reservation_id));
        Ok(id)
    }

    // ------------------------------------------------ Rechnungen

    pub(crate) fn next_number(tx: &Connection, prefix: &str, year: &str) -> Result<String> {
        let pat = format!("{prefix}-{year}-%");
        let max: Option<String> = tx.query_row("SELECT MAX(number) FROM invoices WHERE number LIKE ?", [&pat], |r| r.get(0))?;
        let seq = max.and_then(|m| m.rsplit('-').next().and_then(|n| n.parse::<i64>().ok())).unwrap_or(0) + 1;
        Ok(format!("{prefix}-{year}-{seq:06}"))
    }

    /// Schließt die Rechnung für Fenster 1.
    pub fn close_invoice(&mut self, res_id: i64, today: NaiveDate) -> Result<Invoice> {
        self.close_invoice_window(res_id, 1, None, false, today)
    }

    /// Schließt alle Fenster mit offenen Positionen.
    pub fn close_all_invoices(&mut self, res_id: i64, today: NaiveDate) -> Result<Vec<Invoice>> {
        self.post_lodging(res_id, today)?;
        let mut v = vec![];
        for w in 1..=3 {
            let open = self.postings(res_id)?.iter().any(|p| p.window == w && p.invoice_id.is_none() && p.kind != "payment");
            if open {
                v.push(self.close_invoice_window(res_id, w, None, false, today)?);
            }
        }
        if v.is_empty() {
            return invalid("Keine offenen Positionen");
        }
        Ok(v)
    }

    /// Rechnung für ein Fenster. `only` = Express-Rechnung über ausgewählte Buchungen (beliebig oft möglich).
    pub fn close_invoice_window(&mut self, res_id: i64, window: i64, only: Option<&[i64]>, express: bool, today: NaiveDate) -> Result<Invoice> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        let pre = matches!(r.status, Status::Definite | Status::Option | Status::Tentative);
        if !matches!(r.status, Status::CheckedIn | Status::CheckedOut) && !(pre && express) {
            return invalid("Rechnungen gibt es nach dem Check-in (vorher nur als Express-/Vorausrechnung)");
        }
        if r.status == Status::CheckedIn {
            self.post_lodging(res_id, today)?;
        }
        let ids: Vec<i64> = self
            .postings(res_id)?
            .into_iter()
            .filter(|p| p.invoice_id.is_none() && p.kind != "payment" && p.window == window)
            .filter(|p| only.map(|o| o.contains(&p.id)).unwrap_or(true))
            .map(|p| p.id)
            .collect();
        if ids.is_empty() {
            return invalid("Keine offenen Positionen in diesem Fenster");
        }
        let recipient = self.recipient_text(res_id, window)?;
        let note = if r.invoice_text.is_empty() { self.group_invoice_text(r.group_id)? } else { r.invoice_text.clone() };
        self.create_invoice(Some(res_id), None, window, &ids, &recipient, &note, express, today)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn create_invoice(
        &mut self,
        res_id: Option<i64>,
        group_id: Option<i64>,
        window: i64,
        ids: &[i64],
        recipient: &str,
        note: &str,
        express: bool,
        today: NaiveDate,
    ) -> Result<Invoice> {
        let tx = self.conn.transaction()?;
        let mut total = 0;
        for id in ids {
            total += tx.query_row("SELECT qty*unit_cents FROM postings WHERE id=? AND invoice_id IS NULL", [id], |x| x.get::<_, i64>(0))?;
        }
        let number = Self::next_number(&tx, "R", &today.format("%Y").to_string())?;
        tx.execute(
            "INSERT INTO invoices(number,reservation_id,group_id,created,total_cents,kind,window,recipient,note,express)
             VALUES(?,?,?,?,?,'invoice',?,?,?,?)",
            params![number, res_id, group_id, today.to_string(), total, window, recipient, note, express as i64],
        )?;
        let id = tx.last_insert_rowid();
        for p in ids {
            tx.execute("UPDATE postings SET invoice_id=? WHERE id=?", params![id, p])?;
        }
        tx.commit()?;
        self.log_res("Rechnung", &format!("{number} erstellt ({})", euro(total)), res_id);
        Ok(self.invoice(id)?.expect("gerade angelegt"))
    }

    /// Nachträgliche Korrektur von Empfänger und Hinweistext ohne Storno (Beträge bleiben unverändert).
    pub fn correct_invoice_address(&self, inv_id: i64, recipient: &str, note: &str) -> Result<()> {
        if recipient.trim().is_empty() {
            return invalid("Rechnungsempfänger fehlt");
        }
        let inv = self.invoice(inv_id)?.ok_or_else(|| Error::Invalid("Rechnung nicht gefunden".into()))?;
        self.conn.execute("UPDATE invoices SET recipient=?, note=? WHERE id=?", params![recipient.trim(), note, inv_id])?;
        self.log_res("Rechnung", &format!("{}: Anschrift korrigiert (vorher: {})", inv.number, inv.recipient.replace('\n', ", ")), inv.reservation_id);
        Ok(())
    }

    /// Storniert eine Rechnung per Gutschrift. Die Positionen werden wieder als offene Buchungen angelegt.
    pub fn cancel_invoice(&mut self, inv_id: i64, today: NaiveDate) -> Result<Invoice> {
        let inv = self.invoice(inv_id)?.ok_or_else(|| Error::Invalid("Rechnung nicht gefunden".into()))?;
        if inv.kind != InvoiceKind::Invoice {
            return invalid("Gutschriften können nicht storniert werden");
        }
        if self.is_cancelled_invoice(inv_id)? {
            return invalid("Rechnung wurde bereits storniert");
        }
        let lines = self.invoice_lines(inv_id)?;
        let tx = self.conn.transaction()?;
        let number = Self::next_number(&tx, "G", &today.format("%Y").to_string())?;
        tx.execute(
            "INSERT INTO invoices(number,reservation_id,group_id,created,total_cents,kind,credit_for,window,recipient,note)
             VALUES(?,?,?,?,?,'credit',?,?,?,?)",
            params![number, inv.reservation_id, inv.group_id, today.to_string(), -inv.total_cents, inv_id, inv.window, inv.recipient, format!("Storno zu {}", inv.number)],
        )?;
        let cid = tx.last_insert_rowid();
        for p in &lines {
            for (inv_col, text, unit) in [(Some(cid), format!("Storno {}", p.text), -p.unit_cents), (None, p.text.clone(), p.unit_cents)] {
                tx.execute(
                    "INSERT INTO postings(reservation_id,date,kind,text,qty,unit_cents,vat,invoice_id,window,department,article_id,extra_text)
                     VALUES(?,?,?,?,?,?,?,?,?,?,?,?)",
                    params![
                        if p.reservation_id == 0 { None } else { Some(p.reservation_id) },
                        p.date.to_string(), p.kind, text, p.qty, unit, p.vat, inv_col, p.window, p.department, p.article_id, p.extra_text
                    ],
                )?;
            }
        }
        tx.commit()?;
        self.log_res("Rechnung", &format!("{} storniert durch {number}", inv.number), inv.reservation_id);
        Ok(self.invoice(cid)?.expect("gerade angelegt"))
    }

    pub fn invoice(&self, id: i64) -> Result<Option<Invoice>> {
        Ok(self.conn.query_row(&format!("SELECT {INV_COLS} FROM invoices WHERE id=?"), [id], map_invoice).optional()?)
    }
    pub fn invoices(&self, res_id: i64) -> Result<Vec<Invoice>> {
        let mut s = self.conn.prepare(&format!("SELECT {INV_COLS} FROM invoices WHERE reservation_id=? ORDER BY id"))?;
        let v = s.query_map([res_id], map_invoice)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Rechnungsarchiv: Suche nach Nummer, Empfänger oder Zeitraum.
    pub fn invoice_archive(&self, text: &str, from: NaiveDate, to: NaiveDate) -> Result<Vec<Invoice>> {
        let like = format!("%{}%", text.trim());
        let mut s = self.conn.prepare(&format!(
            "SELECT {INV_COLS} FROM invoices WHERE (number LIKE ?1 OR recipient LIKE ?1) AND created>=?2 AND created<=?3 ORDER BY id DESC LIMIT 2000"
        ))?;
        let v = s.query_map(params![like, from.to_string(), to.to_string()], map_invoice)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn is_cancelled_invoice(&self, inv_id: i64) -> Result<bool> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM invoices WHERE credit_for=?", [inv_id], |r| r.get(0))?;
        Ok(n > 0)
    }
    pub fn invoice_lines(&self, inv_id: i64) -> Result<Vec<Posting>> {
        let mut s = self.conn.prepare(&format!("SELECT {POST_COLS} FROM postings WHERE invoice_id=? ORDER BY date, id"))?;
        let v = s.query_map([inv_id], map_posting)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Zahlungen, die im selben Fenster wie die Rechnung gebucht sind (für den Ausweis auf der Rechnung).
    pub fn invoice_payments(&self, inv: &Invoice) -> Result<i64> {
        let Some(res) = inv.reservation_id else { return Ok(0) };
        Ok(self.postings(res)?.iter().filter(|p| p.kind == "payment" && p.window == inv.window).map(|p| -p.total_cents()).sum())
    }

    /// Rechnung als Klartext (Vorschau am Bildschirm). `net` = Netto-Rechnung (Nettopreise je Position).
    pub fn invoice_text_ex(&self, inv: &Invoice, net: bool) -> Result<String> {
        let lines = self.invoice_lines(inv.id)?;
        let t = totals(&lines);
        let title = match inv.kind {
            InvoiceKind::Invoice => "RECHNUNG",
            InvoiceKind::Credit => "GUTSCHRIFT / STORNO",
        };
        let mut s = format!("{title} {}\nDatum: {}\n\n{}\n\n", inv.number, date_de(inv.created), inv.recipient);
        if let Some(rid) = inv.reservation_id {
            if let Some(r) = self.reservation(rid)? {
                s += &format!("Aufenthalt {} – {}  (Rechnungsfenster {})\n\n", date_de(r.arrival), date_de(r.departure), inv.window);
            }
        }
        for p in &lines {
            let (unit, tot) = if net && p.vat > 0 {
                (net_of(p.unit_cents, p.vat), net_of(p.total_cents(), p.vat))
            } else {
                (p.unit_cents, p.total_cents())
            };
            s += &format!("{}  {:<28} {:>3} x {:>10}  {:>11}  ({} %)\n", p.date.format("%d.%m."), p.text, p.qty, euro(unit), euro(tot), p.vat);
            if !p.extra_text.is_empty() {
                s += &format!("        {}\n", p.extra_text);
            }
        }
        s += "\n";
        for l in &t.vat_lines {
            if l.rate == 0 {
                s += &format!("Nicht steuerbar (Kurtaxe/Abgaben): {:>10}\n", euro(l.gross));
            } else {
                s += &format!("MwSt {:>2} %: netto {:>10}  Steuer {:>10}\n", l.rate, euro(l.net), euro(l.vat));
            }
        }
        s += &format!("\nGesamt brutto: {}\n", euro(t.charges));
        if !inv.note.is_empty() {
            s += &format!("\n{}\n", inv.note);
        }
        Ok(s)
    }
    pub fn invoice_text(&self, inv: &Invoice) -> Result<String> {
        self.invoice_text_ex(inv, false)
    }

    // ------------------------------------------------ Tagesabschluss

    /// Hotel-/Geschäftsdatum: unabhängig von der Uhrzeit, rückt nur durch den Tagesabschluss vor.
    pub fn business_date(&self, fallback: NaiveDate) -> Result<NaiveDate> {
        Ok(self.last_audit()?.map(|d| d + Duration::days(1)).unwrap_or(fallback))
    }

    pub fn audit_issues(&self, day: NaiveDate) -> Result<Vec<String>> {
        let mut out = vec![];
        for r in self.pending_arrivals(day)? {
            let g = self.guest(r.guest_id)?.map(|g| g.display()).unwrap_or_default();
            out.push(format!("Anreise nicht eingecheckt: Res. {} {g} ({})", r.id, date_de(r.arrival)));
        }
        for r in self.overdue_departures(day)? {
            let g = self.guest(r.guest_id)?.map(|g| g.display()).unwrap_or_default();
            out.push(format!("Abreise überfällig: Res. {} {g} (Abreise {})", r.id, date_de(r.departure)));
        }
        let today = day;
        for r in self.expiring_options(today)? {
            out.push(format!("Option abgelaufen: Res. {} (bis {})", r.id, r.option_until.map(date_de).unwrap_or_default()));
        }
        Ok(out)
    }
    /// Offene Reservierungen mit Anreise am oder vor dem Tag (Kandidaten für No-Show).
    pub fn pending_arrivals(&self, day: NaiveDate) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT {RES_COLS} FROM reservations WHERE status IN ('definite','option','tentative') AND arrival<=? ORDER BY arrival"
        ))?;
        let v = s.query_map([day.to_string()], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Eingecheckte Gäste, deren Abreise am oder vor dem Tag liegt (vergessener Check-out).
    pub fn overdue_departures(&self, day: NaiveDate) -> Result<Vec<Reservation>> {
        Ok(self.inhouse()?.into_iter().filter(|r| r.departure <= day).collect())
    }
    /// Optionen, deren Optionsdatum erreicht ist.
    pub fn expiring_options(&self, day: NaiveDate) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT {RES_COLS} FROM reservations WHERE status IN ('option','tentative') AND option_until<>'' AND option_until<=? ORDER BY option_until"
        ))?;
        let v = s.query_map([day.to_string()], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Vergessener Check-out: Aufenthalt um eine Nacht verlängern.
    pub fn extend_one_night(&self, res_id: i64, today: NaiveDate) -> Result<()> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        let mut n = NewReservation::from(&r);
        n.departure = r.departure + Duration::days(1);
        self.update_reservation(res_id, &n, today)
    }

    /// Tagesabschluss: bucht die Nacht für alle Gäste im Haus, protokolliert und schaltet das Hoteldatum weiter.
    /// Offene Punkte (Anreisen/Abreisen) müssen vorher geklärt sein, außer `force`.
    pub fn run_night_audit(&self, day: NaiveDate) -> Result<(usize, Vec<String>)> {
        let mut posted = 0;
        for r in self.inhouse()? {
            posted += self.post_lodging(r.id, day)?;
        }
        let issues = self.audit_issues(day)?;
        self.set_setting("last_audit", &day.to_string())?;
        self.cash_open_day(day + Duration::days(1))?;
        self.log("Tagesabschluss", &format!("{day}: {posted} Buchungen, {} Hinweise", issues.len()));
        Ok((posted, issues))
    }
    pub fn last_audit(&self) -> Result<Option<NaiveDate>> {
        Ok(self.setting("last_audit")?.and_then(|s| NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()))
    }

    // ------------------------------------------------ Entwicklungs-Demodaten

    /// Nur für Entwicklung (`hokesteral --demo`). Wird nie automatisch aufgerufen.
    pub fn seed_demo(&mut self, today: NaiveDate) -> Result<()> {
        self.save_hotel(&Hotel {
            name: "Hotel Demo (Entwicklung)".into(),
            street: "Musterstraße 1".into(),
            zip: "12345".into(),
            city: "Musterstadt".into(),
            city_tax_cents: 250,
            breakfast_cents: 1800,
            ..Default::default()
        })?;
        let ez = self.add_category("Einzelzimmer", 8900, 1)?;
        let dz = self.add_category("Doppelzimmer", 12900, 2)?;
        let su = self.add_category("Suite", 21900, 4)?;
        let mut rooms = vec![];
        for n in 101..=106 {
            rooms.push(self.add_room(&n.to_string(), if n < 103 { ez } else { dz }, 1)?);
        }
        for n in 201..=206 {
            rooms.push(self.add_room(&n.to_string(), if n < 205 { dz } else { su }, 2)?);
        }
        let names = [
            ("Müller", "Anna", "München"),
            ("Schmidt", "Jonas", "Hamburg"),
            ("Weber", "Eva", "Köln"),
            ("Fischer", "Lukas", "Berlin"),
            ("Becker", "Mia", "Leipzig"),
            ("Hoffmann", "Paul", "Dresden"),
        ];
        let mut gids = vec![];
        for (l, f, c) in names {
            gids.push(self.save_guest(&Guest { last_name: l.into(), first_name: f.into(), city: c.into(), country: "DE".into(), ..Default::default() })?);
        }
        self.save_market_code(&Code { code: "GE".into(), name: "Geschäftsreise".into() })?;
        self.save_market_code(&Code { code: "PR".into(), name: "Privat".into() })?;
        self.save_origin_code(&OriginCode { code: "DIR".into(), name: "Direkt".into(), commission_pct: 0.0 })?;
        self.save_origin_code(&OriginCode { code: "OTA".into(), name: "Online-Portal".into(), commission_pct: 15.0 })?;
        self.save_article(&Article { number: "100".into(), name: "Mineralwasser 0,75 l".into(), department: "GAS".into(), price_cents: 590, vat: VAT_STANDARD, track_stock: true, stock: 40, min_stock: 10, ..Default::default() })?;
        self.save_article(&Article { number: "200".into(), name: "Sauna".into(), department: "WEL".into(), price_cents: 1500, vat: VAT_STANDARD, ..Default::default() })?;
        let plan: [(usize, usize, i64, i64, Status); 6] = [
            (0, 0, -1, 3, Status::Definite),
            (1, 2, 0, 2, Status::Definite),
            (2, 3, 1, 4, Status::Definite),
            (3, 7, 2, 3, Status::Option),
            (4, 9, 4, 2, Status::Definite),
            (5, 11, -2, 4, Status::Definite),
        ];
        let rms = self.rooms()?;
        let cats = self.categories()?;
        for (g, room, off, nights, st) in plan {
            let cat = rms.iter().find(|r| r.id == rooms[room]).map(|r| r.category_id).unwrap_or(dz);
            let price = cats.iter().find(|c| c.id == cat).map(|c| c.price_cents).unwrap_or(12900);
            let id = self.create_reservation(&NewReservation {
                guest_id: gids[g],
                room_id: Some(rooms[room]),
                category_id: cat,
                arrival: today + Duration::days(off),
                departure: today + Duration::days(off + nights),
                adults: 2,
                status: st,
                rate_cents: price,
                breakfast: g % 2 == 0,
                market_code: if g % 2 == 0 { "PR".into() } else { "GE".into() },
                origin_code: if g % 3 == 0 { "OTA".into() } else { "DIR".into() },
                option_until: if st == Status::Option { Some(today + Duration::days(1)) } else { None },
                ..Default::default()
            })?;
            if off <= 0 && st == Status::Definite {
                self.check_in(id, today)?;
            }
        }
        Ok(())
    }
}

/// Mehrzeiliger Anschriftenblock aus der Adresskartei.
pub fn address_block(g: &Guest) -> String {
    let mut v = vec![];
    if !g.company.trim().is_empty() {
        v.push(g.company.trim().to_string());
    }
    let name = format!("{} {}", g.first_name.trim(), g.last_name.trim()).trim().to_string();
    if !name.is_empty() {
        v.push(name);
    }
    if !g.street.trim().is_empty() {
        v.push(g.street.trim().to_string());
    }
    let city = format!("{} {}", g.zip.trim(), g.city.trim()).trim().to_string();
    if !city.is_empty() {
        v.push(city);
    }
    if !g.country.trim().is_empty() && g.country.trim() != "DE" {
        v.push(g.country.trim().to_string());
    }
    v.join("\n")
}

/// Nettobetrag aus Brutto (kaufmännisch gerundet).
pub fn net_of(gross: i64, vat: i64) -> i64 {
    let x = gross as f64 * 100.0 / (100.0 + vat as f64);
    x.round() as i64
}
