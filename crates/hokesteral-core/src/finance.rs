//! Kasse und Finanzen: Kassenbuch/Kassenbericht, Gutscheine, Fremdwährungen, Debitoren mit Mahnungen,
//! Kreditkarten (nur maskiert), Passantenverkauf, Zahlungen auf Rechnungen ohne Reservierung.

use crate::db::*;
use crate::model::*;
use chrono::{Duration, Local, NaiveDate};
use rusqlite::{params, OptionalExtension};

impl Db {
    // ------------------------------------------------ Kassenbuch

    pub(crate) fn cash_entry(&self, date: NaiveDate, kind: &str, text: &str, cents: i64) -> Result<()> {
        let user = self.setting("current_user")?.unwrap_or_default();
        self.conn.execute(
            "INSERT INTO cash_entries(date,kind,text,cents,user) VALUES(?,?,?,?,?)",
            params![date.to_string(), kind, text, cents, user],
        )?;
        Ok(())
    }
    /// Einlage (+) oder Entnahme (−) außerhalb von Gästezahlungen (z. B. Wechselgeld, Bankeinzahlung, Ausgabe).
    pub fn cash_move(&self, date: NaiveDate, text: &str, cents: i64) -> Result<()> {
        if text.trim().is_empty() || cents == 0 {
            return invalid("Text und Betrag sind Pflicht");
        }
        if self.cash_closed(date)? {
            return invalid("Die Kasse für diesen Tag ist abgeschlossen");
        }
        self.cash_entry(date, if cents > 0 { "deposit" } else { "withdrawal" }, text.trim(), cents)?;
        self.log("Kasse", &format!("{} {}", text.trim(), euro(cents)));
        Ok(())
    }
    /// Kasse am neuen Tag öffnen: Anfangsbestand = Endbestand des Vortags.
    pub(crate) fn cash_open_day(&self, day: NaiveDate) -> Result<()> {
        let exists: i64 = self.conn.query_row("SELECT COUNT(*) FROM cash_entries WHERE date=? AND kind='open'", [day.to_string()], |r| r.get(0))?;
        if exists == 0 {
            let bal = self.cash_balance(day - Duration::days(1))?;
            self.cash_entry(day, "open", "Anfangsbestand", 0)?;
            let _ = bal;
        }
        Ok(())
    }
    /// Kassenstand am Ende des Tages.
    pub fn cash_balance(&self, day: NaiveDate) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(cents),0) FROM cash_entries WHERE date<=? AND kind NOT IN ('open','close','count')",
            [day.to_string()],
            |r| r.get(0),
        )?)
    }
    pub fn cash_entries(&self, day: NaiveDate) -> Result<Vec<CashEntry>> {
        let mut s = self.conn.prepare("SELECT id,date,kind,text,cents,user FROM cash_entries WHERE date=? ORDER BY id")?;
        let v = s
            .query_map([day.to_string()], |r| {
                Ok(CashEntry { id: r.get(0)?, date: d(r.get(1)?), kind: r.get(2)?, text: r.get(3)?, cents: r.get(4)?, user: r.get(5)? })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn cash_closed(&self, day: NaiveDate) -> Result<bool> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM cash_entries WHERE date=? AND kind='close'", [day.to_string()], |r| r.get(0))?;
        Ok(n > 0)
    }
    /// Kassenabschluss mit gezähltem Bestand; Differenz wird protokolliert.
    pub fn cash_close(&self, day: NaiveDate, counted: i64) -> Result<i64> {
        if self.cash_closed(day)? {
            return invalid("Kasse ist bereits abgeschlossen");
        }
        let soll = self.cash_balance(day)?;
        let diff = counted - soll;
        self.cash_entry(day, "count", &format!("Gezählt {} (Soll {})", euro(counted), euro(soll)), 0)?;
        if diff != 0 {
            self.cash_entry(day, "difference", "Kassendifferenz", diff)?;
        }
        self.cash_entry(day, "close", "Kassenabschluss", 0)?;
        self.log("Kasse", &format!("Abschluss {day}: Differenz {}", euro(diff)));
        Ok(diff)
    }
    /// Kassenbericht als Text.
    pub fn cash_report(&self, day: NaiveDate) -> Result<String> {
        let start = self.cash_balance(day - Duration::days(1))?;
        let mut s = format!("KASSENBERICHT {}\n\nAnfangsbestand: {:>12}\n\n", date_de(day), euro(start));
        for e in self.cash_entries(day)? {
            if e.cents != 0 {
                s += &format!("{:<40} {:>12}  {}\n", e.text, euro(e.cents), e.user);
            }
        }
        s += &format!("\nEndbestand: {:>12}\n", euro(self.cash_balance(day)?));
        if self.cash_closed(day)? {
            s += "Kasse abgeschlossen.\n";
        }
        Ok(s)
    }

    // ------------------------------------------------ Gutscheine

    /// Gutschein verkaufen: legt Gutschein an und erzeugt die Rechnung (Mehrzweckgutschein, keine USt beim Verkauf).
    pub fn sell_voucher(&mut self, value_cents: i64, expires: Option<NaiveDate>, note: &str, method: &str, today: NaiveDate) -> Result<Voucher> {
        if value_cents <= 0 {
            return invalid("Gutscheinwert muss größer 0 sein");
        }
        let code = loop {
            let c = format!("GS-{}", random_code(8));
            let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM vouchers WHERE code=?", [&c], |r| r.get(0))?;
            if n == 0 {
                break c;
            }
        };
        self.conn.execute(
            "INSERT INTO vouchers(code,value_cents,balance_cents,issued,expires,status,note) VALUES(?,?,?,?,?,'open',?)",
            params![code, value_cents, value_cents, today.to_string(), expires.map(|d| d.to_string()).unwrap_or_default(), note],
        )?;
        let id = self.conn.last_insert_rowid();
        self.walk_in_sale(&[(format!("Gutschein {code}"), 1, value_cents, 0, "voucher".to_string())], "Gutscheinverkauf", method, today)?;
        self.log("Gutschein", &format!("verkauft {code} über {}", euro(value_cents)));
        self.voucher_by_id(id)
    }
    fn voucher_by_id(&self, id: i64) -> Result<Voucher> {
        self.conn
            .query_row("SELECT id,code,value_cents,balance_cents,issued,expires,status,note FROM vouchers WHERE id=?", [id], map_voucher)
            .map_err(Into::into)
    }
    pub fn voucher(&self, code: &str) -> Result<Option<Voucher>> {
        Ok(self
            .conn
            .query_row(
                "SELECT id,code,value_cents,balance_cents,issued,expires,status,note FROM vouchers WHERE code=?",
                [code.trim().to_uppercase()],
                map_voucher,
            )
            .optional()?)
    }
    pub fn vouchers(&self) -> Result<Vec<Voucher>> {
        let mut s = self.conn.prepare("SELECT id,code,value_cents,balance_cents,issued,expires,status,note FROM vouchers ORDER BY id DESC")?;
        let v = s.query_map([], map_voucher)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Gutschein (teilweise) einlösen als Zahlung auf eine Reservierung.
    pub fn redeem_voucher(&self, code: &str, res_id: i64, cents: i64, window: i64, today: NaiveDate) -> Result<()> {
        let v = self.voucher(code)?.ok_or_else(|| Error::Invalid("Gutschein nicht gefunden".into()))?;
        if v.status != "open" {
            return invalid("Gutschein ist nicht einlösbar (eingelöst oder storniert)");
        }
        if v.expires.map(|e| e < today).unwrap_or(false) {
            return invalid("Gutschein ist abgelaufen");
        }
        if cents <= 0 || cents > v.balance_cents {
            return invalid(format!("Betrag muss zwischen 0 und {} liegen", euro(v.balance_cents)));
        }
        self.add_payment_window(res_id, today, &format!("Gutschein {}", v.code), cents, window)?;
        let rest = v.balance_cents - cents;
        self.conn.execute(
            "UPDATE vouchers SET balance_cents=?, status=? WHERE id=?",
            params![rest, if rest == 0 { "redeemed" } else { "open" }, v.id],
        )?;
        self.log("Gutschein", &format!("{} eingelöst: {} (Rest {})", v.code, euro(cents), euro(rest)));
        Ok(())
    }
    /// Gutschein stornieren (nur unbenutzt).
    pub fn cancel_voucher(&self, code: &str) -> Result<()> {
        let v = self.voucher(code)?.ok_or_else(|| Error::Invalid("Gutschein nicht gefunden".into()))?;
        if v.balance_cents != v.value_cents || v.status != "open" {
            return invalid("Nur unbenutzte Gutscheine können storniert werden");
        }
        self.conn.execute("UPDATE vouchers SET status='cancelled' WHERE id=?", [v.id])?;
        self.log("Gutschein", &format!("{} storniert", v.code));
        Ok(())
    }

    // ------------------------------------------------ Fremdwährungen

    pub fn save_currency(&self, c: &Currency) -> Result<()> {
        let code = c.code.trim().to_uppercase();
        if code.len() != 3 || c.rate <= 0.0 {
            return invalid("ISO-Code (3 Buchstaben) und Kurs > 0 sind Pflicht");
        }
        if code == "EUR" && (c.rate - 1.0).abs() > f64::EPSILON {
            return invalid("Der Euro-Kurs ist immer 1");
        }
        if self.currencies()?.len() >= 90 && self.currencies()?.iter().all(|x| x.code != code) {
            return invalid("Höchstens 90 Währungen");
        }
        self.conn.execute(
            "INSERT INTO currencies(code,name,rate) VALUES(?1,?2,?3) ON CONFLICT(code) DO UPDATE SET name=?2,rate=?3",
            params![code, c.name.trim(), c.rate],
        )?;
        Ok(())
    }
    pub fn currencies(&self) -> Result<Vec<Currency>> {
        let mut s = self.conn.prepare("SELECT code,name,rate FROM currencies ORDER BY code<>'EUR', code")?;
        let v = s.query_map([], |r| Ok(Currency { code: r.get(0)?, name: r.get(1)?, rate: r.get(2)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_currency(&self, code: &str) -> Result<()> {
        if code == "EUR" {
            return invalid("Euro kann nicht gelöscht werden");
        }
        self.conn.execute("DELETE FROM currencies WHERE code=?", [code])?;
        Ok(())
    }
    /// Zahlung in Fremdwährung: wird zum hinterlegten Kurs in Euro gebucht, Originalbetrag bleibt gespeichert.
    pub fn add_fx_payment(&self, res_id: i64, date: NaiveDate, method: &str, currency: &str, fx_cents: i64, window: i64) -> Result<i64> {
        let c = self.currencies()?.into_iter().find(|c| c.code == currency).ok_or_else(|| Error::Invalid("Währung nicht gefunden".into()))?;
        let eur = (fx_cents as f64 * c.rate).round() as i64;
        let id = self.add_payment_window(res_id, date, &format!("{method} ({} {:.2} @ {})", c.code, fx_cents as f64 / 100.0, c.rate), eur, window)?;
        self.conn.execute("UPDATE postings SET currency=?, fx_cents=? WHERE id=?", params![c.code, -fx_cents, id])?;
        Ok(id)
    }

    // ------------------------------------------------ Debitoren

    /// Rechnung an Debitoren übergeben (Zahlung auf Rechnung): offener Posten mit Fälligkeit.
    pub fn to_debitor(&self, inv_id: i64, days: i64, today: NaiveDate) -> Result<()> {
        let inv = self.invoice(inv_id)?.ok_or_else(|| Error::Invalid("Rechnung nicht gefunden".into()))?;
        if inv.kind != InvoiceKind::Invoice || self.is_cancelled_invoice(inv_id)? {
            return invalid("Nur gültige Rechnungen können an Debitoren übergeben werden");
        }
        let open = inv.total_cents - self.invoice_payments(&inv)?.max(0) - self.invoice_direct_payments(inv_id)?;
        if open <= 0 {
            return invalid("Rechnung ist bereits bezahlt");
        }
        let guest = match inv.reservation_id {
            Some(r) => {
                let res = self.reservation(r)?;
                let bw = self.billing_windows(r)?.into_iter().find(|b| b.window == inv.window).and_then(|b| b.guest_id);
                bw.or(res.map(|x| x.guest_id))
            }
            None => None,
        };
        self.conn.execute(
            "INSERT INTO debitors(invoice_id,guest_id,due,open_cents) VALUES(?,?,?,?)",
            params![inv_id, guest, (today + Duration::days(days)).to_string(), open],
        )?;
        // Ausgleich im Folio: Zahlung „Debitor“, damit der Gast auschecken kann
        if let Some(r) = inv.reservation_id {
            self.add_payment_window(r, today, "Debitor (auf Rechnung)", open, inv.window)?;
        } else {
            self.pay_invoice(inv_id, "Debitor (auf Rechnung)", open, today)?;
        }
        self.log("Debitor", &format!("{} offen {}", inv.number, euro(open)));
        Ok(())
    }
    pub fn debitors(&self, only_open: bool) -> Result<Vec<Debitor>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT id,invoice_id,guest_id,due,open_cents,reminders,last_reminder FROM debitors {} ORDER BY due",
            if only_open { "WHERE open_cents<>0" } else { "" }
        ))?;
        let v = s
            .query_map([], |r| {
                Ok(Debitor {
                    id: r.get(0)?,
                    invoice_id: r.get(1)?,
                    guest_id: r.get(2)?,
                    due: d(r.get(3)?),
                    open_cents: r.get(4)?,
                    reminders: r.get(5)?,
                    last_reminder: r.get(6)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Zahlungseingang auf einen Debitorenposten (Überweisung).
    pub fn debitor_payment(&self, id: i64, cents: i64, today: NaiveDate) -> Result<()> {
        let open: i64 = self.conn.query_row("SELECT open_cents FROM debitors WHERE id=?", [id], |r| r.get(0))?;
        if cents <= 0 || cents > open {
            return invalid(format!("Betrag muss zwischen 0 und {} liegen", euro(open)));
        }
        self.conn.execute("UPDATE debitors SET open_cents=open_cents-? WHERE id=?", params![cents, id])?;
        self.log("Debitor", &format!("Zahlungseingang {} am {today}", euro(cents)));
        Ok(())
    }
    /// Fällige, unbezahlte Posten (Kandidaten für Zahlungserinnerung).
    pub fn overdue_debitors(&self, today: NaiveDate) -> Result<Vec<Debitor>> {
        Ok(self.debitors(true)?.into_iter().filter(|x| x.due < today).collect())
    }
    /// Mahnstufe erhöhen und Erinnerungstext liefern.
    pub fn remind_debitor(&self, id: i64, today: NaiveDate) -> Result<String> {
        let x = self.debitors(false)?.into_iter().find(|x| x.id == id).ok_or_else(|| Error::Invalid("Posten nicht gefunden".into()))?;
        let inv = self.invoice(x.invoice_id)?.ok_or_else(|| Error::Invalid("Rechnung nicht gefunden".into()))?;
        self.conn.execute("UPDATE debitors SET reminders=reminders+1, last_reminder=? WHERE id=?", params![today.to_string(), id])?;
        let h = self.hotel()?;
        let stage = x.reminders + 1;
        Ok(format!(
            "{}\n\n{}\n\n{}. Zahlungserinnerung\n\nRechnung {} vom {} über {}\nOffener Betrag: {}\nFällig seit: {}\n\nBitte überweisen Sie den offenen Betrag innerhalb von 7 Tagen{}.\n\nMit freundlichen Grüßen\n{}",
            h.name,
            inv.recipient,
            stage,
            inv.number,
            date_de(inv.created),
            euro(inv.total_cents),
            euro(x.open_cents),
            date_de(x.due),
            if h.iban.is_empty() { String::new() } else { format!(" auf IBAN {}", h.iban) },
            h.name
        ))
    }

    // ------------------------------------------------ Kreditkarten (nur maskiert)

    /// Speichert nur Marke, letzte 4 Ziffern, Inhaber und Ablauf (keine vollständige Kartennummer, kein CVC).
    pub fn save_card(&self, c: &Card) -> Result<i64> {
        let digits: String = c.last4.chars().filter(|x| x.is_ascii_digit()).collect();
        if digits.len() != 4 {
            return invalid("Bitte nur die letzten 4 Ziffern speichern");
        }
        self.conn.execute(
            "INSERT INTO cards(guest_id,brand,last4,holder,expiry) VALUES(?,?,?,?,?)",
            params![c.guest_id, c.brand.trim(), digits, c.holder.trim(), c.expiry.trim()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn cards(&self, guest_id: i64) -> Result<Vec<Card>> {
        let mut s = self.conn.prepare("SELECT id,guest_id,brand,last4,holder,expiry FROM cards WHERE guest_id=? ORDER BY id")?;
        let v = s
            .query_map([guest_id], |r| {
                Ok(Card { id: r.get(0)?, guest_id: r.get(1)?, brand: r.get(2)?, last4: r.get(3)?, holder: r.get(4)?, expiry: r.get(5)? })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_card(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM cards WHERE id=?", [id])?;
        Ok(())
    }

    // ------------------------------------------------ Passantenverkauf / Rechnungen ohne Reservierung

    /// Verkauf an Laufkundschaft: Positionen (Text, Menge, Einzelpreis, MwSt, Art) → Rechnung + sofortige Zahlung.
    pub fn walk_in_sale(&mut self, items: &[(String, i64, i64, i64, String)], recipient: &str, method: &str, today: NaiveDate) -> Result<Invoice> {
        if items.is_empty() {
            return invalid("Keine Positionen");
        }
        let mut ids = vec![];
        for (text, qty, unit, vat, kind) in items {
            if text.trim().is_empty() || *qty == 0 {
                return invalid("Text und Menge sind Pflicht");
            }
            self.conn.execute(
                "INSERT INTO postings(reservation_id,date,kind,text,qty,unit_cents,vat) VALUES(NULL,?,?,?,?,?,?)",
                params![today.to_string(), if kind.is_empty() { "extra" } else { kind }, text.trim(), qty, unit, vat],
            )?;
            ids.push(self.conn.last_insert_rowid());
        }
        let r = if recipient.trim().is_empty() { "Barverkauf" } else { recipient.trim() };
        let inv = self.create_invoice(None, None, 1, &ids, r, "", true, today)?;
        if inv.total_cents != 0 && !method.is_empty() {
            self.pay_invoice(inv.id, method, inv.total_cents, today)?;
        }
        Ok(inv)
    }
    /// Zahlung direkt auf eine Rechnung ohne Reservierung (Passanten, Gruppen).
    pub fn pay_invoice(&self, inv_id: i64, method: &str, cents: i64, today: NaiveDate) -> Result<()> {
        if cents == 0 {
            return invalid("Betrag darf nicht 0 sein");
        }
        self.conn.execute(
            "INSERT INTO postings(reservation_id,date,kind,text,qty,unit_cents,vat,invoice_id) VALUES(NULL,?,'payment',?,1,?,0,?)",
            params![today.to_string(), format!("Zahlung {method}"), -cents, inv_id],
        )?;
        if self.pay_method_kind(method)? == "cash" {
            self.cash_entry(today, "in", &format!("Rechnung {inv_id}: {method}"), cents)?;
        }
        Ok(())
    }
    pub(crate) fn invoice_direct_payments(&self, inv_id: i64) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(-qty*unit_cents),0) FROM postings WHERE invoice_id=? AND kind='payment'",
            [inv_id],
            |r| r.get(0),
        )?)
    }
    /// Offener Betrag einer Rechnung ohne Reservierung.
    pub fn invoice_open(&self, inv_id: i64) -> Result<i64> {
        let inv = self.invoice(inv_id)?.ok_or_else(|| Error::Invalid("Rechnung nicht gefunden".into()))?;
        Ok(inv.total_cents - self.invoice_direct_payments(inv_id)?)
    }

    /// Kreditlimit-/Depotprüfung: Anzahlungen ohne Rechnung über alle offenen Reservierungen.
    pub fn deposits_held(&self) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(-p.qty*p.unit_cents),0) FROM postings p JOIN reservations r ON r.id=p.reservation_id
             WHERE p.kind='payment' AND r.status IN ('option','tentative','definite')",
            [],
            |r| r.get(0),
        )?)
    }
}

fn map_voucher(r: &rusqlite::Row) -> rusqlite::Result<Voucher> {
    Ok(Voucher {
        id: r.get(0)?,
        code: r.get(1)?,
        value_cents: r.get(2)?,
        balance_cents: r.get(3)?,
        issued: d(r.get(4)?),
        expires: dopt(r.get(5)?),
        status: r.get(6)?,
        note: r.get(7)?,
    })
}

/// Zufallscode aus gut lesbaren Zeichen (ohne 0/O/1/I).
pub fn random_code(n: usize) -> String {
    const CH: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
    let mut buf = vec![0u8; n];
    getrandom::fill(&mut buf).unwrap_or_else(|_| {
        let t = Local::now().timestamp_nanos_opt().unwrap_or(0) as u64;
        for (i, b) in buf.iter_mut().enumerate() {
            *b = (t >> ((i * 7) % 56)) as u8;
        }
    });
    buf.iter().map(|b| CH[*b as usize % CH.len()] as char).collect()
}
