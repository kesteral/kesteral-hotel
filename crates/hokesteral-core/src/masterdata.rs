//! Stammdaten: Preiscodes, Preisplaner, Abteilungen, Artikel/Lager, Finanzwege, Markt-/Herkunftscodes,
//! Kontingente, Verbindungszimmer, Zusatzleistungen, lernende PLZ-Datenbank.

use crate::db::*;
use crate::model::*;
use chrono::NaiveDate;
use rusqlite::{params, OptionalExtension};

impl Db {
    // ------------------------------------------------ Preiscodes

    pub fn save_price_code(&self, p: &PriceCode) -> Result<()> {
        if p.code.trim().is_empty() || p.name.trim().is_empty() {
            return invalid("Code und Bezeichnung sind Pflicht");
        }
        if p.price_cents < 0 {
            return invalid("Preis darf nicht negativ sein");
        }
        self.conn.execute(
            "INSERT INTO price_codes(code,name,price_cents,breakfast,category_id) VALUES(?1,?2,?3,?4,?5)
             ON CONFLICT(code) DO UPDATE SET name=?2,price_cents=?3,breakfast=?4,category_id=?5",
            params![p.code.trim().to_uppercase(), p.name.trim(), p.price_cents, p.breakfast as i64, p.category_id],
        )?;
        self.log("Preiscode", &format!("gespeichert: {}", p.code));
        Ok(())
    }
    pub fn price_codes(&self) -> Result<Vec<PriceCode>> {
        let mut s = self.conn.prepare("SELECT code,name,price_cents,breakfast,category_id FROM price_codes ORDER BY code")?;
        let v = s
            .query_map([], |r| {
                Ok(PriceCode { code: r.get(0)?, name: r.get(1)?, price_cents: r.get(2)?, breakfast: r.get::<_, i64>(3)? != 0, category_id: r.get(4)? })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_price_code(&self, code: &str) -> Result<()> {
        self.conn.execute("DELETE FROM price_codes WHERE code=?", [code])?;
        Ok(())
    }

    // ------------------------------------------------ Preisplaner (bis 10 Preisänderungen je Reservierung)

    pub fn set_price_steps(&self, res_id: i64, steps: &[(NaiveDate, i64)]) -> Result<()> {
        if steps.len() > 10 {
            return invalid("Höchstens 10 Preisänderungen je Reservierung");
        }
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        for (d, c) in steps {
            if *d < r.arrival || *d >= r.departure {
                return invalid(format!("Datum {} liegt außerhalb des Aufenthalts", date_de(*d)));
            }
            if *c < 0 {
                return invalid("Preis darf nicht negativ sein");
            }
        }
        self.conn.execute("DELETE FROM price_steps WHERE reservation_id=?", [res_id])?;
        for (d, c) in steps {
            self.conn.execute("INSERT INTO price_steps(reservation_id,from_date,rate_cents) VALUES(?,?,?)", params![res_id, d.to_string(), c])?;
        }
        self.log_res("Preisplaner", &format!("{} Preisänderungen", steps.len()), Some(res_id));
        if r.status == Status::CheckedIn {
            self.refresh_auto_postings(res_id, self.business_date(chrono::Local::now().date_naive())?.min(r.departure))?;
        }
        Ok(())
    }
    pub fn price_steps(&self, res_id: i64) -> Result<Vec<PriceStep>> {
        let mut s = self.conn.prepare("SELECT id,from_date,rate_cents FROM price_steps WHERE reservation_id=? ORDER BY from_date")?;
        let v = s
            .query_map([res_id], |r| Ok(PriceStep { id: r.get(0)?, from: d(r.get(1)?), rate_cents: r.get(2)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Logispreis einer Nacht unter Berücksichtigung des Preisplaners.
    pub fn rate_for(&self, r: &Reservation, day: NaiveDate) -> Result<i64> {
        Ok(self.price_steps(r.id)?.iter().filter(|s| s.from <= day).last().map(|s| s.rate_cents).unwrap_or(r.rate_cents))
    }

    // ------------------------------------------------ Zusatzleistungen je Reservierung

    pub fn add_res_extra(&self, x: &ResExtra) -> Result<i64> {
        if x.text.trim().is_empty() || x.qty < 1 {
            return invalid("Text und Menge sind Pflicht");
        }
        self.conn.execute(
            "INSERT INTO res_extras(reservation_id,text,qty,unit_cents,vat,daily) VALUES(?,?,?,?,?,?)",
            params![x.reservation_id, x.text.trim(), x.qty, x.unit_cents, x.vat, x.daily as i64],
        )?;
        let id = self.conn.last_insert_rowid();
        self.log_res("Zusatzleistung", &format!("{} ({})", x.text, if x.daily { "täglich" } else { "einmalig" }), Some(x.reservation_id));
        Ok(id)
    }
    pub fn res_extras(&self, res_id: i64) -> Result<Vec<ResExtra>> {
        let mut s = self.conn.prepare("SELECT id,reservation_id,text,qty,unit_cents,vat,daily FROM res_extras WHERE reservation_id=? ORDER BY id")?;
        let v = s
            .query_map([res_id], |r| {
                Ok(ResExtra {
                    id: r.get(0)?,
                    reservation_id: r.get(1)?,
                    text: r.get(2)?,
                    qty: r.get(3)?,
                    unit_cents: r.get(4)?,
                    vat: r.get(5)?,
                    daily: r.get::<_, i64>(6)? != 0,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_res_extra(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM res_extras WHERE id=?", [id])?;
        Ok(())
    }

    // ------------------------------------------------ Abteilungen, Artikel, Lager

    pub fn save_department(&self, code: &str, name: &str) -> Result<()> {
        if code.trim().is_empty() || name.trim().is_empty() {
            return invalid("Code und Bezeichnung sind Pflicht");
        }
        self.conn.execute(
            "INSERT INTO departments(code,name) VALUES(?1,?2) ON CONFLICT(code) DO UPDATE SET name=?2",
            params![code.trim().to_uppercase(), name.trim()],
        )?;
        Ok(())
    }
    pub fn departments(&self) -> Result<Vec<Department>> {
        let mut s = self.conn.prepare("SELECT code,name FROM departments ORDER BY code")?;
        let v = s.query_map([], |r| Ok(Department { code: r.get(0)?, name: r.get(1)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn save_article(&self, a: &Article) -> Result<i64> {
        if a.number.trim().is_empty() || a.name.trim().is_empty() {
            return invalid("Artikelnummer und Bezeichnung sind Pflicht");
        }
        if ![0, VAT_FOOD, VAT_STANDARD].contains(&a.vat) {
            return invalid("Steuersatz muss 0, 7 oder 19 % sein");
        }
        if a.id == 0 {
            self.conn.execute(
                "INSERT INTO articles(number,name,department,price_cents,vat,track_stock,stock,min_stock) VALUES(?,?,?,?,?,?,?,?)",
                params![a.number.trim(), a.name.trim(), a.department, a.price_cents, a.vat, a.track_stock as i64, a.stock, a.min_stock],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "UPDATE articles SET number=?,name=?,department=?,price_cents=?,vat=?,track_stock=?,stock=?,min_stock=? WHERE id=?",
                params![a.number.trim(), a.name.trim(), a.department, a.price_cents, a.vat, a.track_stock as i64, a.stock, a.min_stock, a.id],
            )?;
            Ok(a.id)
        }
    }
    pub fn articles(&self) -> Result<Vec<Article>> {
        let mut s = self.conn.prepare("SELECT id,number,name,department,price_cents,vat,track_stock,stock,min_stock FROM articles ORDER BY number")?;
        let v = s.query_map([], map_article)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn article(&self, id: i64) -> Result<Option<Article>> {
        Ok(self
            .conn
            .query_row("SELECT id,number,name,department,price_cents,vat,track_stock,stock,min_stock FROM articles WHERE id=?", [id], map_article)
            .optional()?)
    }
    pub fn delete_article(&self, id: i64) -> Result<()> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM postings WHERE article_id=?", [id], |r| r.get(0))?;
        if n > 0 {
            return invalid("Artikel wurde bereits gebucht und kann nicht gelöscht werden");
        }
        self.conn.execute("DELETE FROM articles WHERE id=?", [id])?;
        Ok(())
    }
    /// Lagerzugang / Inventurkorrektur.
    pub fn adjust_stock(&self, id: i64, delta: i64, reason: &str) -> Result<()> {
        self.conn.execute("UPDATE articles SET stock=stock+? WHERE id=?", params![delta, id])?;
        self.log("Lager", &format!("Artikel {id}: {delta:+} ({reason})"));
        Ok(())
    }
    /// Artikel mit Bestand unter Mindestmenge.
    pub fn low_stock(&self) -> Result<Vec<Article>> {
        Ok(self.articles()?.into_iter().filter(|a| a.track_stock && a.stock < a.min_stock).collect())
    }

    // ------------------------------------------------ Finanzwege (Zahlungsarten)

    pub fn save_pay_method(&self, p: &PayMethod) -> Result<()> {
        if p.code.trim().is_empty() || p.name.trim().is_empty() {
            return invalid("Code und Bezeichnung sind Pflicht");
        }
        if !(0..=5).contains(&p.copies) {
            return invalid("Kopien: 0 bis 5");
        }
        if p.id == 0 {
            self.conn.execute(
                "INSERT INTO pay_methods(code,name,copies,kind) VALUES(?,?,?,?)",
                params![p.code.trim(), p.name.trim(), p.copies, p.kind],
            )?;
        } else {
            self.conn.execute(
                "UPDATE pay_methods SET code=?,name=?,copies=?,kind=? WHERE id=?",
                params![p.code.trim(), p.name.trim(), p.copies, p.kind, p.id],
            )?;
        }
        Ok(())
    }
    pub fn pay_methods(&self) -> Result<Vec<PayMethod>> {
        let mut s = self.conn.prepare("SELECT id,code,name,copies,kind FROM pay_methods ORDER BY code")?;
        let v = s
            .query_map([], |r| Ok(PayMethod { id: r.get(0)?, code: r.get(1)?, name: r.get(2)?, copies: r.get(3)?, kind: r.get(4)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_pay_method(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM pay_methods WHERE id=?", [id])?;
        Ok(())
    }
    pub(crate) fn pay_method_kind(&self, name: &str) -> Result<String> {
        Ok(self
            .conn
            .query_row("SELECT kind FROM pay_methods WHERE name=?", [name], |r| r.get(0))
            .optional()?
            .unwrap_or_else(|| if name == "Bar" { "cash".into() } else { "other".into() }))
    }

    // ------------------------------------------------ Markt- und Herkunftscodes

    pub fn save_market_code(&self, c: &Code) -> Result<()> {
        if c.code.trim().is_empty() {
            return invalid("Code fehlt");
        }
        self.conn.execute(
            "INSERT INTO market_codes(code,name) VALUES(?1,?2) ON CONFLICT(code) DO UPDATE SET name=?2",
            params![c.code.trim().to_uppercase(), c.name.trim()],
        )?;
        Ok(())
    }
    pub fn market_codes(&self) -> Result<Vec<Code>> {
        let mut s = self.conn.prepare("SELECT code,name FROM market_codes ORDER BY code")?;
        let v = s.query_map([], |r| Ok(Code { code: r.get(0)?, name: r.get(1)? }))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_market_code(&self, code: &str) -> Result<()> {
        self.conn.execute("DELETE FROM market_codes WHERE code=?", [code])?;
        Ok(())
    }
    pub fn save_origin_code(&self, c: &OriginCode) -> Result<()> {
        if c.code.trim().is_empty() {
            return invalid("Code fehlt");
        }
        if !(0.0..=100.0).contains(&c.commission_pct) {
            return invalid("Provision muss zwischen 0 und 100 % liegen");
        }
        self.conn.execute(
            "INSERT INTO origin_codes(code,name,commission_pct) VALUES(?1,?2,?3) ON CONFLICT(code) DO UPDATE SET name=?2,commission_pct=?3",
            params![c.code.trim().to_uppercase(), c.name.trim(), c.commission_pct],
        )?;
        Ok(())
    }
    pub fn origin_codes(&self) -> Result<Vec<OriginCode>> {
        let mut s = self.conn.prepare("SELECT code,name,commission_pct FROM origin_codes ORDER BY code")?;
        let v = s
            .query_map([], |r| Ok(OriginCode { code: r.get(0)?, name: r.get(1)?, commission_pct: r.get(2)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_origin_code(&self, code: &str) -> Result<()> {
        self.conn.execute("DELETE FROM origin_codes WHERE code=?", [code])?;
        Ok(())
    }
    /// Pflichtfelder Markt-/Herkunftscode (konfigurierbar).
    pub fn codes_required(&self) -> Result<(bool, bool)> {
        Ok((self.setting("require_market")?.as_deref() == Some("1"), self.setting("require_origin")?.as_deref() == Some("1")))
    }
    pub fn set_codes_required(&self, market: bool, origin: bool) -> Result<()> {
        self.set_setting("require_market", if market { "1" } else { "0" })?;
        self.set_setting("require_origin", if origin { "1" } else { "0" })
    }

    // ------------------------------------------------ Kontingente

    pub fn save_allotment(&self, a: &Allotment) -> Result<i64> {
        if a.name.trim().is_empty() || a.rooms < 1 || a.to <= a.from {
            return invalid("Name, Zeitraum und Zimmeranzahl müssen gültig sein");
        }
        let rel = a.release.map(|d| d.to_string()).unwrap_or_default();
        if a.id == 0 {
            // Kontingent darf die freie Kapazität nicht überschreiten
            if self.free_in_category(a.category_id, a.from, a.to, None)? < a.rooms {
                return invalid("Nicht genug freie Zimmer für dieses Kontingent");
            }
            self.conn.execute(
                "INSERT INTO allotments(name,category_id,from_date,to_date,rooms,release_date) VALUES(?,?,?,?,?,?)",
                params![a.name.trim(), a.category_id, a.from.to_string(), a.to.to_string(), a.rooms, rel],
            )?;
            let id = self.conn.last_insert_rowid();
            self.log("Kontingent", &format!("angelegt: {}", a.name));
            Ok(id)
        } else {
            self.conn.execute(
                "UPDATE allotments SET name=?,category_id=?,from_date=?,to_date=?,rooms=?,release_date=? WHERE id=?",
                params![a.name.trim(), a.category_id, a.from.to_string(), a.to.to_string(), a.rooms, rel, a.id],
            )?;
            Ok(a.id)
        }
    }
    pub fn allotments(&self) -> Result<Vec<Allotment>> {
        let mut s = self.conn.prepare("SELECT id,name,category_id,from_date,to_date,rooms,release_date FROM allotments ORDER BY from_date")?;
        let v = s
            .query_map([], |r| {
                Ok(Allotment {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    category_id: r.get(2)?,
                    from: d(r.get(3)?),
                    to: d(r.get(4)?),
                    rooms: r.get(5)?,
                    release: dopt(r.get(6)?),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_allotment(&self, id: i64) -> Result<()> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE allotment_id=? AND status NOT IN ('cancelled','no_show')",
            [id],
            |r| r.get(0),
        )?;
        if n > 0 {
            return invalid("Kontingent hat noch Reservierungen");
        }
        self.conn.execute("DELETE FROM allotments WHERE id=?", [id])?;
        Ok(())
    }
    /// Abgerufene Zimmer eines Kontingents am Tag.
    pub fn allotment_used(&self, id: i64, day: NaiveDate, ignore: Option<i64>) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE allotment_id=?1 AND status NOT IN ('cancelled','no_show') AND arrival<=?2 AND departure>?2 AND id<>?3",
            params![id, day.to_string(), ignore.unwrap_or(-1)],
            |r| r.get(0),
        )?)
    }
    pub(crate) fn check_allotment(&self, id: i64, n: &NewReservation, ignore: Option<i64>) -> Result<()> {
        let a = self.allotments()?.into_iter().find(|a| a.id == id).ok_or_else(|| Error::Invalid("Kontingent nicht gefunden".into()))?;
        if a.category_id != n.category_id {
            return invalid("Kontingent gilt für eine andere Kategorie");
        }
        if n.arrival < a.from || n.departure > a.to {
            return invalid("Aufenthalt liegt außerhalb des Kontingents");
        }
        let mut day = n.arrival;
        while day < n.departure {
            if self.allotment_used(id, day, ignore)? >= a.rooms {
                return invalid(format!("Kontingent am {} ausgeschöpft", date_de(day)));
            }
            day += chrono::Duration::days(1);
        }
        Ok(())
    }

    // ------------------------------------------------ Verbindungszimmer

    pub fn link_rooms(&self, a: i64, b: i64, kind: &str) -> Result<()> {
        if a == b {
            return invalid("Bitte zwei verschiedene Zimmer wählen");
        }
        let (x, y) = if a < b { (a, b) } else { (b, a) };
        self.conn.execute("INSERT OR REPLACE INTO room_links(a,b,kind) VALUES(?,?,?)", params![x, y, kind])?;
        Ok(())
    }
    pub fn unlink_rooms(&self, a: i64, b: i64) -> Result<()> {
        let (x, y) = if a < b { (a, b) } else { (b, a) };
        self.conn.execute("DELETE FROM room_links WHERE a=? AND b=?", params![x, y])?;
        Ok(())
    }
    pub fn room_links(&self) -> Result<Vec<(i64, i64, String)>> {
        let mut s = self.conn.prepare("SELECT a,b,kind FROM room_links ORDER BY a,b")?;
        let v = s.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Verbindungszimmer des Zimmers.
    pub fn linked_rooms(&self, room: i64) -> Result<Vec<i64>> {
        Ok(self.room_links()?.into_iter().filter_map(|(a, b, _)| if a == room { Some(b) } else if b == room { Some(a) } else { None }).collect())
    }

    // ------------------------------------------------ Beherbergungsabgabe (Prozent vom Logis)

    pub fn lodging_tax_pct(&self) -> Result<Option<f64>> {
        Ok(self.setting("lodging_tax_pct")?.and_then(|v| v.replace(',', ".").parse::<f64>().ok()).filter(|p| *p > 0.0))
    }
    pub fn set_lodging_tax_pct(&self, pct: f64) -> Result<()> {
        if !(0.0..=25.0).contains(&pct) {
            return invalid("Abgabe muss zwischen 0 und 25 % liegen");
        }
        self.set_setting("lodging_tax_pct", &pct.to_string())
    }

    // ------------------------------------------------ Lernende PLZ-/Ortsdatenbank

    pub(crate) fn learn_zip(&self, zip: &str, country: &str, city: &str) {
        let (z, c, ci) = (zip.trim(), country.trim().to_uppercase(), city.trim());
        if z.is_empty() || ci.is_empty() {
            return;
        }
        let c = if c.is_empty() { "DE".to_string() } else { c };
        let _ = self.conn.execute(
            "INSERT INTO zip_learn(zip,country,city) VALUES(?1,?2,?3) ON CONFLICT(zip,country) DO UPDATE SET city=?3",
            params![z, c, ci],
        );
    }
    /// Ort (und Bundesland/Vorwahl, falls bekannt) zur PLZ: zuerst gelernte Einträge, dann eingebaute Tabelle.
    pub fn lookup_zip(&self, zip: &str, country: &str) -> Result<Option<(String, String, String)>> {
        let c = if country.trim().is_empty() { "DE".to_string() } else { country.trim().to_uppercase() };
        if let Some(x) = self
            .conn
            .query_row("SELECT city,state,prefix FROM zip_learn WHERE zip=? AND country=?", params![zip.trim(), c], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
            })
            .optional()?
        {
            let st = if x.1.is_empty() { crate::zip::state_for(&c, zip).unwrap_or_default().to_string() } else { x.1 };
            return Ok(Some((x.0, st, x.2)));
        }
        Ok(crate::zip::builtin(&c, zip.trim()).map(|(city, st, pre)| (city.to_string(), st.to_string(), pre.to_string())))
    }
}

fn map_article(r: &rusqlite::Row) -> rusqlite::Result<Article> {
    Ok(Article {
        id: r.get(0)?,
        number: r.get(1)?,
        name: r.get(2)?,
        department: r.get(3)?,
        price_cents: r.get(4)?,
        vat: r.get(5)?,
        track_stock: r.get::<_, i64>(6)? != 0,
        stock: r.get(7)?,
        min_stock: r.get(8)?,
    })
}

impl Db {
    // ---------------------------------------------------------------- Business-Pakete
    /// Bestandteile eines Paketartikels: (Artikel-ID, Anteil in Cent).
    pub fn article_parts(&self, package: i64) -> Result<Vec<(i64, i64)>> {
        let mut st = self.conn.prepare("SELECT part_id, share_cents FROM article_parts WHERE package_id=? ORDER BY rowid")?;
        let v = st.query_map([package], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn set_article_part(&self, package: i64, part: i64, share_cents: i64) -> Result<()> {
        if package == part {
            return invalid("Ein Paket kann sich nicht selbst enthalten");
        }
        if !self.article_parts(part)?.is_empty() {
            return invalid("Pakete können keine Pakete enthalten");
        }
        if share_cents <= 0 {
            self.conn.execute("DELETE FROM article_parts WHERE package_id=? AND part_id=?", params![package, part])?;
        } else {
            self.conn.execute("INSERT OR REPLACE INTO article_parts(package_id,part_id,share_cents) VALUES (?,?,?)", params![package, part, share_cents])?;
        }
        Ok(())
    }

    // ---------------------------------------------------------------- Marketingaktionen
    pub fn save_campaign(&self, c: &Campaign) -> Result<i64> {
        if c.name.trim().is_empty() {
            return invalid("Name der Aktion fehlt");
        }
        if c.end < c.start {
            return invalid("Ende liegt vor dem Beginn");
        }
        let p = params![c.name.trim(), c.start.to_string(), c.end.to_string(), c.channel, c.target, c.notes, c.status, c.reached, c.bookings];
        if c.id == 0 {
            self.conn.execute("INSERT INTO campaigns(name,start,end,channel,target,notes,status,reached,bookings) VALUES (?,?,?,?,?,?,?,?,?)", p)?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute("UPDATE campaigns SET name=?1,start=?2,end=?3,channel=?4,target=?5,notes=?6,status=?7,reached=?8,bookings=?9 WHERE id=?10", params![c.name.trim(), c.start.to_string(), c.end.to_string(), c.channel, c.target, c.notes, c.status, c.reached, c.bookings, c.id])?;
            Ok(c.id)
        }
    }
    pub fn campaigns(&self) -> Result<Vec<Campaign>> {
        let mut st = self.conn.prepare("SELECT id,name,start,end,channel,target,notes,status,reached,bookings FROM campaigns ORDER BY start DESC")?;
        let v = st
            .query_map([], |r| {
                Ok(Campaign {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    start: d(r.get(2)?),
                    end: d(r.get(3)?),
                    channel: r.get(4)?,
                    target: r.get(5)?,
                    notes: r.get(6)?,
                    status: r.get(7)?,
                    reached: r.get(8)?,
                    bookings: r.get(9)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_campaign(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM campaigns WHERE id=?", [id])?;
        Ok(())
    }
    /// Reservierungen mit diesem Herkunftscode und Anreise ab Aktionsbeginn bis 90 Tage nach Ende (Erfolgskontrolle).
    pub fn campaign_bookings(&self, c: &Campaign, origin_code: &str) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE origin_code=? AND arrival>=? AND arrival<=date(?, '+90 day')",
            params![origin_code, c.start.to_string(), c.end.to_string()],
            |r| r.get(0),
        )?)
    }
}
