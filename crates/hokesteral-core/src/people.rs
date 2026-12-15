//! Gäste-CRM und Datenschutz: Familien-/Partnerverknüpfungen, Einwilligungsprotokoll, Anonymisierung,
//! automatische Löschfristen, Auskunft (Art. 15 DSGVO), Geburtstage, Umsatzhistorie, Adressexport, Mailing-Selektion.

use crate::db::*;
use crate::model::*;
use chrono::{Datelike, Duration, Local, NaiveDate};
use rusqlite::params;

/// Filter für Mailing/Selektion (alle Felder optional).
#[derive(Debug, Clone, Default)]
pub struct GuestFilter {
    pub text: String,
    pub country: String,
    pub zip_prefix: String,
    pub city: String,
    pub mail_code: String,
    pub ind_code: String,
    pub color: String,
    pub with_email: bool,
    pub consent_only: bool,
    pub company_only: bool,
    pub stayed_from: Option<NaiveDate>,
    pub stayed_to: Option<NaiveDate>,
    pub min_stays: i64,
    pub min_revenue_cents: i64,
    pub birthday_month: u32,
    pub market_code: String,
    pub origin_code: String,
    pub nationality: String,
}

impl Db {
    // ------------------------------------------------ Verknüpfungen (Familie, Begleitpersonen, Partner/Firma)

    pub fn link_guests(&self, a: i64, b: i64, relation: &str) -> Result<()> {
        if a == b {
            return invalid("Bitte zwei verschiedene Adressen wählen");
        }
        self.conn.execute("INSERT OR REPLACE INTO guest_links(guest_id,other_id,relation) VALUES(?,?,?)", params![a, b, relation.trim()])?;
        Ok(())
    }
    pub fn unlink_guests(&self, a: i64, b: i64) -> Result<()> {
        self.conn.execute("DELETE FROM guest_links WHERE (guest_id=?1 AND other_id=?2) OR (guest_id=?2 AND other_id=?1)", params![a, b])?;
        Ok(())
    }
    /// Verknüpfte Adressen (beidseitig): (Gast, Beziehung).
    pub fn guest_links(&self, id: i64) -> Result<Vec<(Guest, String)>> {
        let mut s = self.conn.prepare(
            "SELECT other_id, relation FROM guest_links WHERE guest_id=?1 UNION SELECT guest_id, relation FROM guest_links WHERE other_id=?1",
        )?;
        let pairs: Vec<(i64, String)> = s.query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        let mut v = vec![];
        for (gid, rel) in pairs {
            if let Some(g) = self.guest(gid)? {
                v.push((g, rel));
            }
        }
        Ok(v)
    }

    // ------------------------------------------------ Einwilligungen

    /// Einwilligung protokollieren (Datum, Zeit, Mitarbeiter, Art, Nachweis/Notiz).
    pub fn record_consent(&self, guest_id: i64, kind: &str, given: bool, note: &str) -> Result<()> {
        let user = self.setting("current_user")?.unwrap_or_default();
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        self.conn.execute(
            "INSERT INTO consent_log(guest_id,ts,user,kind,given,note) VALUES(?,?,?,?,?,?)",
            params![guest_id, ts, user, kind, given as i64, note],
        )?;
        if kind == "marketing" {
            self.conn.execute(
                "UPDATE guests SET consent_marketing=?, consent_at=? WHERE id=?",
                params![given as i64, if given { ts.clone() } else { String::new() }, guest_id],
            )?;
        }
        Ok(())
    }
    /// (Zeit, Mitarbeiter, Art, erteilt, Notiz)
    pub fn consents(&self, guest_id: i64) -> Result<Vec<(String, String, String, bool, String)>> {
        let mut s = self.conn.prepare("SELECT ts,user,kind,given,note FROM consent_log WHERE guest_id=? ORDER BY id DESC")?;
        let v = s
            .query_map([guest_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get::<_, i64>(3)? != 0, r.get(4)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    // ------------------------------------------------ Löschen / Anonymisieren

    /// Anonymisiert eine Adresse. Rechnungen bleiben (Aufbewahrungspflicht), dort steht der Empfänger als Text.
    pub fn anonymize_guest(&self, id: i64) -> Result<()> {
        let open: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE (guest_id=?1 OR booker_id=?1) AND status IN ('option','tentative','definite','checked_in')",
            [id],
            |r| r.get(0),
        )?;
        if open > 0 {
            return invalid("Gast hat offene Reservierungen");
        }
        self.conn.execute(
            "UPDATE guests SET last_name='Anonymisiert', first_name='', company='', email='', phone='', street='', zip='', city='',
             notes='', birthdate='', id_number='', mail1='', mail2='', mail3='', mail4='', mail5='', ind1='', ind2='', ind3='', ind4='', ind5='',
             protected_notes='', consent_marketing=0, consent_at='', anonymized=1 WHERE id=?",
            [id],
        )?;
        self.conn.execute("DELETE FROM cards WHERE guest_id=?", [id])?;
        self.conn.execute("DELETE FROM guest_links WHERE guest_id=?1 OR other_id=?1", [id])?;
        self.conn.execute("UPDATE correspondences SET body='' WHERE guest_id=?", [id])?;
        self.conn.execute("UPDATE reservations SET companions='' WHERE guest_id=?", [id])?;
        self.log("Datenschutz", &format!("Adresse {id} anonymisiert"));
        Ok(())
    }
    /// Adressen ohne Aufenthalt seit `years` Jahren (und ohne offene Reservierung) – Kandidaten zur Löschung.
    pub fn retention_candidates(&self, years: i64, today: NaiveDate) -> Result<Vec<Guest>> {
        let cutoff = today - Duration::days(365 * years);
        let mut s = self.conn.prepare(&format!(
            "SELECT {GUEST_COLS} FROM guests g WHERE anonymized=0 AND NOT EXISTS (
               SELECT 1 FROM reservations r WHERE (r.guest_id=g.id OR r.booker_id=g.id) AND (r.departure>=?1 OR r.status IN ('option','tentative','definite','checked_in')))
             ORDER BY last_name"
        ))?;
        let v = s.query_map([cutoff.to_string()], map_guest)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// „Adressleichen“: Adressen ganz ohne Reservierung, Korrespondenz oder Verknüpfung.
    pub fn orphan_guests(&self) -> Result<Vec<Guest>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT {GUEST_COLS} FROM guests g WHERE anonymized=0
               AND NOT EXISTS (SELECT 1 FROM reservations r WHERE r.guest_id=g.id OR r.booker_id=g.id)
               AND NOT EXISTS (SELECT 1 FROM correspondences c WHERE c.guest_id=g.id)
               AND NOT EXISTS (SELECT 1 FROM billing_windows b WHERE b.guest_id=g.id)
             ORDER BY last_name"
        ))?;
        let v = s.query_map([], map_guest)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Datenschutz-Lauf: anonymisiert (mit Aufenthalten) bzw. löscht (ohne) alle Kandidaten. Gibt die Anzahl zurück.
    pub fn apply_retention(&self, years: i64, today: NaiveDate) -> Result<usize> {
        let mut n = 0;
        for g in self.retention_candidates(years, today)? {
            if self.delete_guest(g.id).is_err() {
                self.anonymize_guest(g.id)?;
            }
            n += 1;
        }
        self.log("Datenschutz", &format!("Löschfrist {years} Jahre: {n} Adressen bereinigt"));
        Ok(n)
    }
    /// Auskunft nach Art. 15 DSGVO als Text.
    pub fn guest_data_export(&self, id: i64) -> Result<String> {
        let g = self.guest(id)?.ok_or_else(|| Error::Invalid("Gast nicht gefunden".into()))?;
        let mut s = format!("AUSKUNFT ÜBER GESPEICHERTE DATEN (Art. 15 DSGVO)\nStand: {}\n\n", Local::now().format("%d.%m.%Y %H:%M"));
        for (k, v) in [
            ("Name", g.display()),
            ("Firma", g.company.clone()),
            ("Straße", g.street.clone()),
            ("PLZ/Ort", format!("{} {}", g.zip, g.city)),
            ("Land", g.country.clone()),
            ("E-Mail", g.email.clone()),
            ("Telefon", g.phone.clone()),
            ("Geburtsdatum", g.birthdate.clone()),
            ("Staatsangehörigkeit", g.nationality.clone()),
            ("Ausweisnummer", g.id_number.clone()),
            ("Bemerkung", g.notes.clone()),
            ("Werbeeinwilligung", if g.consent_marketing { format!("ja, seit {}", g.consent_at) } else { "nein".into() }),
        ] {
            if !v.trim().is_empty() {
                s += &format!("{k}: {v}\n");
            }
        }
        s += "\nAufenthalte:\n";
        for r in self.guest_stays(id)? {
            s += &format!("  {} – {}  {}\n", date_de(r.arrival), date_de(r.departure), r.status.label());
        }
        s += "\nEinwilligungen:\n";
        for (ts, user, kind, given, note) in self.consents(id)? {
            s += &format!("  {ts} {kind}: {} ({user}) {note}\n", if given { "erteilt" } else { "widerrufen" });
        }
        s += "\nKorrespondenz:\n";
        for c in self.correspondences(Some(id), None)? {
            s += &format!("  {} {} {}\n", c.ts, c.kind, c.subject);
        }
        let cards = self.cards(id)?;
        if !cards.is_empty() {
            s += "\nZahlungskarten (maskiert):\n";
            for c in cards {
                s += &format!("  {} **** {}\n", c.brand, c.last4);
            }
        }
        Ok(s)
    }

    // ------------------------------------------------ Geburtstage, Historie, Umsatz

    /// Gäste mit Geburtstag in den nächsten `days` Tagen (inkl. heute): (Gast, Datum).
    pub fn birthdays(&self, today: NaiveDate, days: i64) -> Result<Vec<(Guest, NaiveDate)>> {
        let mut out = vec![];
        let mut s = self.conn.prepare(&format!("SELECT {GUEST_COLS} FROM guests WHERE birthdate<>'' AND anonymized=0"))?;
        let all: Vec<Guest> = s.query_map([], map_guest)?.collect::<std::result::Result<_, _>>()?;
        for g in all {
            let Some(b) = parse_birth(&g.birthdate) else { continue };
            for y in [today.year(), today.year() + 1] {
                if let Some(d) = NaiveDate::from_ymd_opt(y, b.month(), b.day()).or_else(|| NaiveDate::from_ymd_opt(y, 3, 1)) {
                    if d >= today && d <= today + Duration::days(days) {
                        out.push((g.clone(), d));
                        break;
                    }
                }
            }
        }
        out.sort_by_key(|(_, d)| *d);
        Ok(out)
    }
    /// Umsatz (brutto, ohne Zahlungen) und Anzahl Aufenthalte/Nächte eines Gastes.
    pub fn guest_revenue(&self, id: i64) -> Result<(i64, i64, i64)> {
        let (stays, nights): (i64, i64) = self.conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(julianday(departure)-julianday(arrival)),0) FROM reservations
             WHERE guest_id=? AND status IN ('checked_in','checked_out')",
            [id],
            |r| Ok((r.get(0)?, r.get::<_, f64>(1)? as i64)),
        )?;
        let rev: i64 = self.conn.query_row(
            "SELECT COALESCE(SUM(p.qty*p.unit_cents),0) FROM postings p JOIN reservations r ON r.id=p.reservation_id
             WHERE (r.guest_id=?1 OR r.booker_id=?1) AND p.kind<>'payment'",
            [id],
            |r| r.get(0),
        )?;
        Ok((rev, stays, nights))
    }

    /// Selektion für Mailing/Export.
    pub fn select_guests(&self, f: &GuestFilter) -> Result<Vec<Guest>> {
        let like = |s: &str| format!("%{}%", s.trim());
        let mut s = self.conn.prepare(&format!(
            "SELECT {GUEST_COLS} FROM guests g WHERE anonymized=0
              AND (?1='' OR last_name LIKE ?2 OR first_name LIKE ?2 OR company LIKE ?2)
              AND (?3='' OR country=?3) AND (?4='' OR zip LIKE ?4||'%') AND (?5='' OR city LIKE ?6)
              AND (?7='' OR ?7 IN (mail1,mail2,mail3,mail4,mail5)) AND (?8='' OR ?8 IN (ind1,ind2,ind3,ind4,ind5))
              AND (?9='' OR color=?9) AND (?10=0 OR email<>'') AND (?11=0 OR consent_marketing=1) AND (?12=0 OR company<>'')
              AND (?13='' OR nationality=?13)
            ORDER BY last_name COLLATE NOCASE, first_name COLLATE NOCASE"
        ))?;
        let rows: Vec<Guest> = s
            .query_map(
                params![
                    f.text.trim(),
                    like(&f.text),
                    f.country.trim().to_uppercase(),
                    f.zip_prefix.trim(),
                    f.city.trim(),
                    like(&f.city),
                    f.mail_code.trim(),
                    f.ind_code.trim(),
                    f.color.trim(),
                    f.with_email as i64,
                    f.consent_only as i64,
                    f.company_only as i64,
                    f.nationality.trim().to_uppercase()
                ],
                map_guest,
            )?
            .collect::<std::result::Result<_, _>>()?;
        let needs_stays = f.stayed_from.is_some() || f.stayed_to.is_some() || f.min_stays > 0 || !f.market_code.is_empty() || !f.origin_code.is_empty();
        let mut out = vec![];
        for g in rows {
            if f.birthday_month > 0 && parse_birth(&g.birthdate).map(|b| b.month()) != Some(f.birthday_month) {
                continue;
            }
            if needs_stays {
                let stays: Vec<Reservation> = self
                    .guest_stays(g.id)?
                    .into_iter()
                    .filter(|r| matches!(r.status, Status::CheckedIn | Status::CheckedOut | Status::Definite))
                    .filter(|r| f.stayed_from.map(|d| r.departure >= d).unwrap_or(true))
                    .filter(|r| f.stayed_to.map(|d| r.arrival <= d).unwrap_or(true))
                    .filter(|r| f.market_code.is_empty() || r.market_code == f.market_code)
                    .filter(|r| f.origin_code.is_empty() || r.origin_code == f.origin_code)
                    .collect();
                if (stays.len() as i64) < f.min_stays.max(1) {
                    continue;
                }
            }
            if f.min_revenue_cents > 0 && self.guest_revenue(g.id)?.0 < f.min_revenue_cents {
                continue;
            }
            out.push(g);
        }
        Ok(out)
    }
}

/// Geburtsdatum aus TT.MM.JJJJ oder JJJJ-MM-TT.
pub fn parse_birth(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.trim(), "%d.%m.%Y").or_else(|_| NaiveDate::parse_from_str(s.trim(), "%Y-%m-%d")).ok()
}

/// CSV (Semikolon, UTF-8 mit BOM, für Excel) einer Adressliste.
pub fn guests_csv(list: &[Guest]) -> String {
    let esc = |s: &str| {
        if s.contains([';', '"', '\n']) {
            format!("\"{}\"", s.replace('"', "\"\""))
        } else {
            s.to_string()
        }
    };
    let mut out = String::from("\u{feff}Nachname;Vorname;Firma;Straße;PLZ;Ort;Land;E-Mail;Telefon;Geburtsdatum;Mailing1;Mailing2;Mailing3;Mailing4;Mailing5;Werbeeinwilligung\n");
    for g in list {
        let f = [
            &g.last_name, &g.first_name, &g.company, &g.street, &g.zip, &g.city, &g.country, &g.email, &g.phone, &g.birthdate, &g.mail[0], &g.mail[1],
            &g.mail[2], &g.mail[3], &g.mail[4],
        ];
        out += &f.iter().map(|s| esc(s)).collect::<Vec<_>>().join(";");
        out += if g.consent_marketing { ";ja\n" } else { ";nein\n" };
    }
    out
}
