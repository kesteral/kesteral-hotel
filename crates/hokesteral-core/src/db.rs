//! Persistenz (SQLite) und Geschäftsregeln: Kern, Gäste, Reservierungen, Auswertungen.
//! Weitere Bereiche: billing, masterdata, groups, finance, comm, people, users, reportlib, exports.

use crate::model::*;
use chrono::{Duration, Local, NaiveDate};
use rusqlite::{params, Connection, OptionalExtension, Row};

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Datenbank: {0}")]
    Db(#[from] rusqlite::Error),
    #[error("{0}")]
    Invalid(String),
    #[error("Datei: {0}")]
    Io(#[from] std::io::Error),
}
pub type Result<T> = std::result::Result<T, Error>;

pub(crate) fn invalid<T>(m: impl Into<String>) -> Result<T> {
    Err(Error::Invalid(m.into()))
}
pub(crate) fn missing<T>(what: &str) -> Result<T> {
    invalid(format!("{what} nicht gefunden"))
}

pub const SCHEMA_VERSION: i64 = 5;

/// Version 1 (Ausgangsschema). Spätere Änderungen stehen in den MIGRATE_*-Blöcken.
pub(crate) const SCHEMA_V1: &str = "
CREATE TABLE IF NOT EXISTS categories(
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, price_cents INTEGER NOT NULL, capacity INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS rooms(
  id INTEGER PRIMARY KEY, number TEXT NOT NULL UNIQUE, category_id INTEGER NOT NULL REFERENCES categories(id),
  floor INTEGER NOT NULL DEFAULT 0, hk TEXT NOT NULL DEFAULT 'clean');
CREATE TABLE IF NOT EXISTS guests(
  id INTEGER PRIMARY KEY, last_name TEXT NOT NULL, first_name TEXT NOT NULL DEFAULT '', company TEXT NOT NULL DEFAULT '',
  email TEXT NOT NULL DEFAULT '', phone TEXT NOT NULL DEFAULT '', street TEXT NOT NULL DEFAULT '',
  zip TEXT NOT NULL DEFAULT '', city TEXT NOT NULL DEFAULT '', country TEXT NOT NULL DEFAULT 'DE', notes TEXT NOT NULL DEFAULT '');
CREATE TABLE IF NOT EXISTS reservations(
  id INTEGER PRIMARY KEY, guest_id INTEGER NOT NULL REFERENCES guests(id),
  room_id INTEGER REFERENCES rooms(id), category_id INTEGER NOT NULL REFERENCES categories(id),
  arrival TEXT NOT NULL, departure TEXT NOT NULL, adults INTEGER NOT NULL DEFAULT 1,
  status TEXT NOT NULL, rate_cents INTEGER NOT NULL, breakfast INTEGER NOT NULL DEFAULT 0, note TEXT NOT NULL DEFAULT '',
  CHECK (departure > arrival));
CREATE INDEX IF NOT EXISTS ix_res_dates ON reservations(arrival, departure);
CREATE TABLE IF NOT EXISTS invoices(
  id INTEGER PRIMARY KEY, number TEXT NOT NULL UNIQUE, reservation_id INTEGER NOT NULL REFERENCES reservations(id),
  created TEXT NOT NULL, total_cents INTEGER NOT NULL);
CREATE TABLE IF NOT EXISTS postings(
  id INTEGER PRIMARY KEY, reservation_id INTEGER NOT NULL REFERENCES reservations(id),
  date TEXT NOT NULL, kind TEXT NOT NULL, text TEXT NOT NULL, qty INTEGER NOT NULL, unit_cents INTEGER NOT NULL,
  vat INTEGER NOT NULL, invoice_id INTEGER REFERENCES invoices(id));
CREATE INDEX IF NOT EXISTS ix_post_res ON postings(reservation_id);
";

const MIGRATE_V2: &str = "
ALTER TABLE guests ADD COLUMN birthdate TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN nationality TEXT NOT NULL DEFAULT 'DE';
ALTER TABLE guests ADD COLUMN id_number TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN companions TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN tax_exempt INTEGER NOT NULL DEFAULT 0;
ALTER TABLE invoices ADD COLUMN kind TEXT NOT NULL DEFAULT 'invoice';
ALTER TABLE invoices ADD COLUMN credit_for INTEGER;
CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS audit(id INTEGER PRIMARY KEY, ts TEXT NOT NULL, action TEXT NOT NULL, detail TEXT NOT NULL);
";

const MIGRATE_V5: &str = "
CREATE TABLE IF NOT EXISTS owners (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    address TEXT NOT NULL DEFAULT '',
    email TEXT NOT NULL DEFAULT '',
    iban TEXT NOT NULL DEFAULT '',
    share_pct REAL NOT NULL DEFAULT 70,
    notes TEXT NOT NULL DEFAULT ''
);
CREATE TABLE IF NOT EXISTS room_owners (
    room_id INTEGER PRIMARY KEY REFERENCES rooms(id) ON DELETE CASCADE,
    owner_id INTEGER NOT NULL REFERENCES owners(id) ON DELETE CASCADE
);
";
const MIGRATE_V4: &str = "
CREATE TABLE IF NOT EXISTS article_parts (
    package_id INTEGER NOT NULL REFERENCES articles(id) ON DELETE CASCADE,
    part_id INTEGER NOT NULL REFERENCES articles(id),
    share_cents INTEGER NOT NULL,
    PRIMARY KEY (package_id, part_id)
);
CREATE TABLE IF NOT EXISTS campaigns (
    id INTEGER PRIMARY KEY,
    name TEXT NOT NULL,
    start TEXT NOT NULL,
    end TEXT NOT NULL,
    channel TEXT NOT NULL DEFAULT '',
    target TEXT NOT NULL DEFAULT '',
    notes TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT 'geplant',
    reached INTEGER NOT NULL DEFAULT 0,
    bookings INTEGER NOT NULL DEFAULT 0
);
";
const MIGRATE_V3: &str = "
ALTER TABLE guests ADD COLUMN mail1 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN mail2 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN mail3 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN mail4 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN mail5 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN ind1 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN ind2 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN ind3 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN ind4 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN ind5 TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN special_price_cents INTEGER;
ALTER TABLE guests ADD COLUMN color TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN protected_notes TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN consent_marketing INTEGER NOT NULL DEFAULT 0;
ALTER TABLE guests ADD COLUMN consent_at TEXT NOT NULL DEFAULT '';
ALTER TABLE guests ADD COLUMN anonymized INTEGER NOT NULL DEFAULT 0;
ALTER TABLE reservations ADD COLUMN booker_id INTEGER;
ALTER TABLE reservations ADD COLUMN checkin_note TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN checkout_note TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN price_code TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN market_code TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN origin_code TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN group_id INTEGER;
ALTER TABLE reservations ADD COLUMN allotment_id INTEGER;
ALTER TABLE reservations ADD COLUMN option_until TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN res_code TEXT NOT NULL DEFAULT '';
ALTER TABLE reservations ADD COLUMN invoice_text TEXT NOT NULL DEFAULT '';
ALTER TABLE audit ADD COLUMN res INTEGER;
ALTER TABLE audit ADD COLUMN user TEXT NOT NULL DEFAULT '';

CREATE TABLE invoices_new(
  id INTEGER PRIMARY KEY, number TEXT NOT NULL UNIQUE, reservation_id INTEGER REFERENCES reservations(id),
  group_id INTEGER, created TEXT NOT NULL, total_cents INTEGER NOT NULL, kind TEXT NOT NULL DEFAULT 'invoice',
  credit_for INTEGER, window INTEGER NOT NULL DEFAULT 1, recipient TEXT NOT NULL DEFAULT '',
  note TEXT NOT NULL DEFAULT '', express INTEGER NOT NULL DEFAULT 0);
INSERT INTO invoices_new(id,number,reservation_id,created,total_cents,kind,credit_for)
  SELECT id,number,reservation_id,created,total_cents,kind,credit_for FROM invoices;
CREATE TABLE postings_new(
  id INTEGER PRIMARY KEY, reservation_id INTEGER REFERENCES reservations(id),
  date TEXT NOT NULL, kind TEXT NOT NULL, text TEXT NOT NULL, qty INTEGER NOT NULL, unit_cents INTEGER NOT NULL,
  vat INTEGER NOT NULL, invoice_id INTEGER REFERENCES invoices(id), window INTEGER NOT NULL DEFAULT 1,
  department TEXT NOT NULL DEFAULT '', article_id INTEGER, extra_text TEXT NOT NULL DEFAULT '',
  currency TEXT NOT NULL DEFAULT 'EUR', fx_cents INTEGER NOT NULL DEFAULT 0);
INSERT INTO postings_new(id,reservation_id,date,kind,text,qty,unit_cents,vat,invoice_id)
  SELECT id,reservation_id,date,kind,text,qty,unit_cents,vat,invoice_id FROM postings;
DROP TABLE postings;
DROP TABLE invoices;
ALTER TABLE invoices_new RENAME TO invoices;
ALTER TABLE postings_new RENAME TO postings;
CREATE INDEX IF NOT EXISTS ix_post_res ON postings(reservation_id);
CREATE INDEX IF NOT EXISTS ix_post_inv ON postings(invoice_id);
CREATE INDEX IF NOT EXISTS ix_inv_res ON invoices(reservation_id);

CREATE TABLE billing_windows(reservation_id INTEGER NOT NULL, window INTEGER NOT NULL, guest_id INTEGER,
  recipient TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT '', PRIMARY KEY(reservation_id, window));
CREATE TABLE billing_rules(reservation_id INTEGER NOT NULL, kind TEXT NOT NULL, window INTEGER NOT NULL,
  PRIMARY KEY(reservation_id, kind));
CREATE TABLE price_codes(code TEXT PRIMARY KEY, name TEXT NOT NULL, price_cents INTEGER NOT NULL,
  breakfast INTEGER NOT NULL DEFAULT 0, category_id INTEGER);
CREATE TABLE price_steps(id INTEGER PRIMARY KEY, reservation_id INTEGER NOT NULL, from_date TEXT NOT NULL,
  rate_cents INTEGER NOT NULL);
CREATE TABLE departments(code TEXT PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE articles(id INTEGER PRIMARY KEY, number TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
  department TEXT NOT NULL DEFAULT '', price_cents INTEGER NOT NULL DEFAULT 0, vat INTEGER NOT NULL DEFAULT 19,
  track_stock INTEGER NOT NULL DEFAULT 0, stock INTEGER NOT NULL DEFAULT 0, min_stock INTEGER NOT NULL DEFAULT 0);
CREATE TABLE pay_methods(id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
  copies INTEGER NOT NULL DEFAULT 1, kind TEXT NOT NULL DEFAULT 'cash');
CREATE TABLE market_codes(code TEXT PRIMARY KEY, name TEXT NOT NULL);
CREATE TABLE origin_codes(code TEXT PRIMARY KEY, name TEXT NOT NULL, commission_pct REAL NOT NULL DEFAULT 0);
CREATE TABLE groups(id INTEGER PRIMARY KEY, name TEXT NOT NULL, status TEXT NOT NULL DEFAULT 'definite',
  remark TEXT NOT NULL DEFAULT '', invoice_text TEXT NOT NULL DEFAULT '', res_code TEXT NOT NULL DEFAULT '',
  contact_guest_id INTEGER, created TEXT NOT NULL DEFAULT '');
CREATE TABLE allotments(id INTEGER PRIMARY KEY, name TEXT NOT NULL, category_id INTEGER NOT NULL,
  from_date TEXT NOT NULL, to_date TEXT NOT NULL, rooms INTEGER NOT NULL, release_date TEXT NOT NULL DEFAULT '');
CREATE TABLE room_links(a INTEGER NOT NULL, b INTEGER NOT NULL, kind TEXT NOT NULL DEFAULT 'connecting',
  PRIMARY KEY(a, b));
CREATE TABLE guest_links(guest_id INTEGER NOT NULL, other_id INTEGER NOT NULL, relation TEXT NOT NULL DEFAULT '',
  PRIMARY KEY(guest_id, other_id));
CREATE TABLE messages(id INTEGER PRIMARY KEY, reservation_id INTEGER, text TEXT NOT NULL, created TEXT NOT NULL,
  done INTEGER NOT NULL DEFAULT 0);
CREATE TABLE appointments(id INTEGER PRIMARY KEY, due TEXT NOT NULL, text TEXT NOT NULL, done INTEGER NOT NULL DEFAULT 0);
CREATE TABLE notebook(id INTEGER PRIMARY KEY, ts TEXT NOT NULL, user TEXT NOT NULL DEFAULT '', text TEXT NOT NULL,
  archived INTEGER NOT NULL DEFAULT 0);
CREATE TABLE vouchers(id INTEGER PRIMARY KEY, code TEXT NOT NULL UNIQUE, value_cents INTEGER NOT NULL,
  balance_cents INTEGER NOT NULL, issued TEXT NOT NULL, expires TEXT NOT NULL DEFAULT '',
  status TEXT NOT NULL DEFAULT 'open', note TEXT NOT NULL DEFAULT '');
CREATE TABLE currencies(code TEXT PRIMARY KEY, name TEXT NOT NULL, rate REAL NOT NULL);
CREATE TABLE cash_entries(id INTEGER PRIMARY KEY, date TEXT NOT NULL, kind TEXT NOT NULL, text TEXT NOT NULL,
  cents INTEGER NOT NULL, user TEXT NOT NULL DEFAULT '');
CREATE TABLE correspondences(id INTEGER PRIMARY KEY, guest_id INTEGER, reservation_id INTEGER, ts TEXT NOT NULL,
  kind TEXT NOT NULL, subject TEXT NOT NULL DEFAULT '', body TEXT NOT NULL DEFAULT '', path TEXT NOT NULL DEFAULT '');
CREATE TABLE templates(id INTEGER PRIMARY KEY, name TEXT NOT NULL, lang TEXT NOT NULL DEFAULT 'de',
  subject TEXT NOT NULL DEFAULT '', body TEXT NOT NULL DEFAULT '');
CREATE TABLE users(id INTEGER PRIMARY KEY, login TEXT NOT NULL UNIQUE, name TEXT NOT NULL, role TEXT NOT NULL,
  pw_hash TEXT NOT NULL, pw_salt TEXT NOT NULL, active INTEGER NOT NULL DEFAULT 1);
CREATE TABLE consent_log(id INTEGER PRIMARY KEY, guest_id INTEGER NOT NULL, ts TEXT NOT NULL,
  user TEXT NOT NULL DEFAULT '', kind TEXT NOT NULL, given INTEGER NOT NULL, note TEXT NOT NULL DEFAULT '');
CREATE TABLE meeting_rooms(id INTEGER PRIMARY KEY, name TEXT NOT NULL, capacity INTEGER NOT NULL DEFAULT 0,
  parent_id INTEGER, price_cents INTEGER NOT NULL DEFAULT 0);
CREATE TABLE events(id INTEGER PRIMARY KEY, guest_id INTEGER, room_id INTEGER NOT NULL, date TEXT NOT NULL,
  from_time TEXT NOT NULL, to_time TEXT NOT NULL, title TEXT NOT NULL DEFAULT '', persons INTEGER NOT NULL DEFAULT 0,
  status TEXT NOT NULL DEFAULT 'definite', price_cents INTEGER NOT NULL DEFAULT 0, note TEXT NOT NULL DEFAULT '',
  reservation_id INTEGER);
CREATE TABLE zip_learn(zip TEXT NOT NULL, country TEXT NOT NULL, city TEXT NOT NULL, state TEXT NOT NULL DEFAULT '',
  prefix TEXT NOT NULL DEFAULT '', PRIMARY KEY(zip, country));
CREATE TABLE report_stacks(name TEXT NOT NULL, report TEXT NOT NULL, PRIMARY KEY(name, report));
CREATE TABLE res_extras(id INTEGER PRIMARY KEY, reservation_id INTEGER NOT NULL, text TEXT NOT NULL, qty INTEGER NOT NULL DEFAULT 1,
  unit_cents INTEGER NOT NULL, vat INTEGER NOT NULL, daily INTEGER NOT NULL DEFAULT 0);
CREATE TABLE debitors(id INTEGER PRIMARY KEY, invoice_id INTEGER NOT NULL UNIQUE, guest_id INTEGER, due TEXT NOT NULL,
  open_cents INTEGER NOT NULL, reminders INTEGER NOT NULL DEFAULT 0, last_reminder TEXT NOT NULL DEFAULT '');
CREATE TABLE cards(id INTEGER PRIMARY KEY, guest_id INTEGER NOT NULL, brand TEXT NOT NULL, last4 TEXT NOT NULL,
  holder TEXT NOT NULL DEFAULT '', expiry TEXT NOT NULL DEFAULT '');

INSERT INTO departments(code,name) VALUES('HOT','Hotel'),('GAS','Gastronomie'),('WEL','Wellness'),('SON','Sonstiges');
INSERT INTO pay_methods(code,name,copies,kind) VALUES
  ('1','Bar',1,'cash'),('2','Karte',1,'card'),('3','Überweisung',1,'transfer'),
  ('4','Gutschein',1,'voucher'),('5','Debitor (auf Rechnung)',2,'debitor');
INSERT INTO currencies(code,name,rate) VALUES('EUR','Euro',1.0);
";

pub(crate) const GUEST_COLS: &str = "id,last_name,first_name,company,email,phone,street,zip,city,country,notes,birthdate,nationality,id_number,\
mail1,mail2,mail3,mail4,mail5,ind1,ind2,ind3,ind4,ind5,special_price_cents,color,protected_notes,consent_marketing,consent_at,anonymized";
pub(crate) const RES_COLS: &str = "id,guest_id,room_id,category_id,arrival,departure,adults,status,rate_cents,breakfast,note,companions,tax_exempt,\
booker_id,checkin_note,checkout_note,price_code,market_code,origin_code,group_id,allotment_id,option_until,res_code,invoice_text";
pub(crate) const POST_COLS: &str =
    "id,reservation_id,date,kind,text,qty,unit_cents,vat,invoice_id,window,department,article_id,extra_text,currency,fx_cents";
pub(crate) const INV_COLS: &str = "id,number,reservation_id,created,total_cents,kind,credit_for,group_id,window,recipient,note,express";

pub(crate) fn d(s: String) -> NaiveDate {
    NaiveDate::parse_from_str(&s, "%Y-%m-%d").unwrap_or_default()
}
pub(crate) fn dopt(s: String) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(&s, "%Y-%m-%d").ok()
}
pub(crate) fn map_guest(r: &Row) -> rusqlite::Result<Guest> {
    Ok(Guest {
        id: r.get(0)?,
        last_name: r.get(1)?,
        first_name: r.get(2)?,
        company: r.get(3)?,
        email: r.get(4)?,
        phone: r.get(5)?,
        street: r.get(6)?,
        zip: r.get(7)?,
        city: r.get(8)?,
        country: r.get(9)?,
        notes: r.get(10)?,
        birthdate: r.get(11)?,
        nationality: r.get(12)?,
        id_number: r.get(13)?,
        mail: [r.get(14)?, r.get(15)?, r.get(16)?, r.get(17)?, r.get(18)?],
        ind: [r.get(19)?, r.get(20)?, r.get(21)?, r.get(22)?, r.get(23)?],
        special_price_cents: r.get(24)?,
        color: r.get(25)?,
        protected_notes: r.get(26)?,
        consent_marketing: r.get::<_, i64>(27)? != 0,
        consent_at: r.get(28)?,
        anonymized: r.get::<_, i64>(29)? != 0,
    })
}
pub(crate) fn map_res(r: &Row) -> rusqlite::Result<Reservation> {
    Ok(Reservation {
        id: r.get(0)?,
        guest_id: r.get(1)?,
        room_id: r.get(2)?,
        category_id: r.get(3)?,
        arrival: d(r.get(4)?),
        departure: d(r.get(5)?),
        adults: r.get(6)?,
        status: Status::from_code(&r.get::<_, String>(7)?),
        rate_cents: r.get(8)?,
        breakfast: r.get::<_, i64>(9)? != 0,
        note: r.get(10)?,
        companions: r.get(11)?,
        tax_exempt: r.get::<_, i64>(12)? != 0,
        booker_id: r.get(13)?,
        checkin_note: r.get(14)?,
        checkout_note: r.get(15)?,
        price_code: r.get(16)?,
        market_code: r.get(17)?,
        origin_code: r.get(18)?,
        group_id: r.get(19)?,
        allotment_id: r.get(20)?,
        option_until: dopt(r.get(21)?),
        res_code: r.get(22)?,
        invoice_text: r.get(23)?,
    })
}
pub(crate) fn map_posting(r: &Row) -> rusqlite::Result<Posting> {
    Ok(Posting {
        id: r.get(0)?,
        reservation_id: r.get::<_, Option<i64>>(1)?.unwrap_or(0),
        date: d(r.get(2)?),
        kind: r.get(3)?,
        text: r.get(4)?,
        qty: r.get(5)?,
        unit_cents: r.get(6)?,
        vat: r.get(7)?,
        invoice_id: r.get(8)?,
        window: r.get(9)?,
        department: r.get(10)?,
        article_id: r.get(11)?,
        extra_text: r.get(12)?,
        currency: r.get(13)?,
        fx_cents: r.get(14)?,
    })
}
pub(crate) fn map_invoice(r: &Row) -> rusqlite::Result<Invoice> {
    Ok(Invoice {
        id: r.get(0)?,
        number: r.get(1)?,
        reservation_id: r.get(2)?,
        created: d(r.get(3)?),
        total_cents: r.get(4)?,
        kind: if r.get::<_, String>(5)? == "credit" { InvoiceKind::Credit } else { InvoiceKind::Invoice },
        credit_for: r.get(6)?,
        group_id: r.get(7)?,
        window: r.get(8)?,
        recipient: r.get(9)?,
        note: r.get(10)?,
        express: r.get::<_, i64>(11)? != 0,
    })
}

pub struct Db {
    pub(crate) conn: Connection,
}

impl Db {
    pub fn open(path: &str) -> Result<Db> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // Zweite Verbindung (Handy-Ansicht) darf kurz warten statt „database is locked“ zu melden.
        conn.busy_timeout(std::time::Duration::from_secs(5))?;
        Self::init(conn)
    }
    pub fn open_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }
    pub(crate) fn init(conn: Connection) -> Result<Db> {
        let db = Db { conn };
        db.migrate()?;
        db.conn.pragma_update(None, "foreign_keys", "ON")?;
        Ok(db)
    }

    fn version(&self) -> Result<i64> {
        Ok(self.conn.pragma_query_value(None, "user_version", |r| r.get(0))?)
    }

    fn migrate(&self) -> Result<()> {
        let v = self.version()?;
        if v > SCHEMA_VERSION {
            return invalid(format!(
                "Die Datenbank stammt von einer neueren Programmversion (Schema {v}, bekannt {SCHEMA_VERSION})"
            ));
        }
        if v < SCHEMA_VERSION {
            // Tabellen-Umbauten brauchen ausgeschaltete Fremdschlüsselprüfung (außerhalb der Transaktion setzen).
            self.conn.pragma_update(None, "foreign_keys", "OFF")?;
            self.conn.execute_batch("BEGIN")?;
            let run = || -> rusqlite::Result<()> {
                self.conn.execute_batch(SCHEMA_V1)?;
                if v < 2 {
                    self.conn.execute_batch(MIGRATE_V2)?;
                }
                if v < 3 {
                    self.conn.execute_batch(MIGRATE_V3)?;
                }
                if v < 4 {
                    self.conn.execute_batch(MIGRATE_V4)?;
                }
                if v < 5 {
                    self.conn.execute_batch(MIGRATE_V5)?;
                }
                self.conn.pragma_update(None, "user_version", SCHEMA_VERSION)?;
                Ok(())
            };
            match run() {
                Ok(()) => self.conn.execute_batch("COMMIT")?,
                Err(e) => {
                    let _ = self.conn.execute_batch("ROLLBACK");
                    return Err(e.into());
                }
            }
        }
        Ok(())
    }

    pub fn schema_version(&self) -> Result<i64> {
        self.version()
    }

    pub fn is_empty(&self) -> Result<bool> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms", [], |r| r.get(0))?;
        Ok(n == 0)
    }

    // ------------------------------------------------ Einstellungen, Protokoll

    pub fn setting(&self, key: &str) -> Result<Option<String>> {
        Ok(self.conn.query_row("SELECT value FROM settings WHERE key=?", [key], |r| r.get(0)).optional()?)
    }
    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
            params![key, value],
        )?;
        Ok(())
    }
    pub fn hotel(&self) -> Result<Hotel> {
        let s = |k: &str| -> Result<String> { Ok(self.setting(k)?.unwrap_or_default()) };
        let n = |k: &str, default: i64| -> Result<i64> { Ok(self.setting(k)?.and_then(|v| v.parse().ok()).unwrap_or(default)) };
        Ok(Hotel {
            name: s("name")?,
            street: s("street")?,
            zip: s("zip")?,
            city: s("city")?,
            phone: s("phone")?,
            email: s("email")?,
            vat_id: s("vat_id")?,
            iban: s("iban")?,
            city_tax_cents: n("city_tax_cents", 0)?,
            breakfast_cents: n("breakfast_cents", 1800)?,
            invoice_footer: s("invoice_footer")?,
            doc_lang: s("doc_lang")?,
            invoice_layout: s("invoice_layout")?,
        })
    }
    pub fn save_hotel(&self, h: &Hotel) -> Result<()> {
        if h.name.trim().is_empty() {
            return invalid("Hotelname fehlt");
        }
        if h.city_tax_cents < 0 || h.breakfast_cents < 0 {
            return invalid("Beträge dürfen nicht negativ sein");
        }
        for (k, v) in [
            ("name", h.name.clone()),
            ("street", h.street.clone()),
            ("zip", h.zip.clone()),
            ("city", h.city.clone()),
            ("phone", h.phone.clone()),
            ("email", h.email.clone()),
            ("vat_id", h.vat_id.clone()),
            ("iban", h.iban.clone()),
            ("city_tax_cents", h.city_tax_cents.to_string()),
            ("breakfast_cents", h.breakfast_cents.to_string()),
            ("invoice_footer", h.invoice_footer.clone()),
            ("doc_lang", h.doc_lang.clone()),
            ("invoice_layout", h.invoice_layout.clone()),
        ] {
            self.set_setting(k, &v)?;
        }
        self.log("Einstellungen", "Hotelstammdaten gespeichert");
        Ok(())
    }

    /// Protokolleintrag. Fehler beim Protokollieren stoppen nie die Hauptaktion.
    pub(crate) fn log(&self, action: &str, detail: &str) {
        self.log_res(action, detail, None);
    }
    pub(crate) fn log_res(&self, action: &str, detail: &str, res: Option<i64>) {
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
        let user = self.setting("current_user").ok().flatten().unwrap_or_default();
        let _ = self.conn.execute(
            "INSERT INTO audit(ts,action,detail,res,user) VALUES(?,?,?,?,?)",
            params![ts, action, detail, res, user],
        );
    }
    /// Aktuell angemeldeter Benutzer (für das Protokoll).
    pub fn set_current_user(&self, name: &str) -> Result<()> {
        self.set_setting("current_user", name)
    }
    pub fn audit_log(&self, limit: i64) -> Result<Vec<(String, String, String)>> {
        let mut s = self.conn.prepare("SELECT ts,action,detail FROM audit ORDER BY id DESC LIMIT ?")?;
        let v = s.query_map([limit], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Historie einer Reservierung: (Zeit, Benutzer, Aktion, Detail).
    pub fn reservation_history(&self, res_id: i64) -> Result<Vec<(String, String, String, String)>> {
        let mut s = self.conn.prepare("SELECT ts,user,action,detail FROM audit WHERE res=? ORDER BY id DESC LIMIT 200")?;
        let v = s.query_map([res_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    // ------------------------------------------------ Kategorien und Zimmer

    pub fn add_category(&self, name: &str, price_cents: i64, capacity: i64) -> Result<i64> {
        if name.trim().is_empty() {
            return invalid("Name fehlt");
        }
        if price_cents < 0 || capacity < 1 {
            return invalid("Preis und Kapazität müssen gültig sein");
        }
        self.conn.execute("INSERT INTO categories(name,price_cents,capacity) VALUES(?,?,?)", params![name.trim(), price_cents, capacity])?;
        let id = self.conn.last_insert_rowid();
        self.log("Kategorie", &format!("angelegt: {name}"));
        Ok(id)
    }
    pub fn update_category(&self, c: &Category) -> Result<()> {
        if c.name.trim().is_empty() || c.price_cents < 0 || c.capacity < 1 {
            return invalid("Name, Preis und Kapazität müssen gültig sein");
        }
        self.conn.execute(
            "UPDATE categories SET name=?,price_cents=?,capacity=? WHERE id=?",
            params![c.name.trim(), c.price_cents, c.capacity, c.id],
        )?;
        self.log("Kategorie", &format!("geändert: {}", c.name));
        Ok(())
    }
    pub fn delete_category(&self, id: i64) -> Result<()> {
        let rooms: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE category_id=?", [id], |r| r.get(0))?;
        let res: i64 = self.conn.query_row("SELECT COUNT(*) FROM reservations WHERE category_id=?", [id], |r| r.get(0))?;
        if rooms > 0 || res > 0 {
            return invalid("Kategorie wird noch von Zimmern oder Reservierungen verwendet");
        }
        self.conn.execute("DELETE FROM categories WHERE id=?", [id])?;
        self.log("Kategorie", &format!("gelöscht: {id}"));
        Ok(())
    }
    pub fn categories(&self) -> Result<Vec<Category>> {
        let mut s = self.conn.prepare("SELECT id,name,price_cents,capacity FROM categories ORDER BY id")?;
        let v = s
            .query_map([], |r| Ok(Category { id: r.get(0)?, name: r.get(1)?, price_cents: r.get(2)?, capacity: r.get(3)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    pub fn add_room(&self, number: &str, category_id: i64, floor: i64) -> Result<i64> {
        if number.trim().is_empty() {
            return invalid("Zimmernummer fehlt");
        }
        let exists: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE number=?", [number.trim()], |r| r.get(0))?;
        if exists > 0 {
            return invalid(format!("Zimmer {} existiert bereits", number.trim()));
        }
        self.conn.execute("INSERT INTO rooms(number,category_id,floor) VALUES(?,?,?)", params![number.trim(), category_id, floor])?;
        let id = self.conn.last_insert_rowid();
        self.log("Zimmer", &format!("angelegt: {}", number.trim()));
        Ok(id)
    }
    /// Legt Zimmer `from..=to` an (nur numerische Nummern). Bestehende werden übersprungen.
    pub fn add_room_range(&self, from: i64, to: i64, category_id: i64, floor: i64) -> Result<usize> {
        if to < from || to - from > 500 {
            return invalid("Ungültiger Zimmerbereich");
        }
        let mut n = 0;
        for no in from..=to {
            if self.add_room(&no.to_string(), category_id, floor).is_ok() {
                n += 1;
            }
        }
        Ok(n)
    }
    pub fn update_room(&self, id: i64, number: &str, category_id: i64, floor: i64) -> Result<()> {
        if number.trim().is_empty() {
            return invalid("Zimmernummer fehlt");
        }
        let dup: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE number=? AND id<>?", params![number.trim(), id], |r| r.get(0))?;
        if dup > 0 {
            return invalid(format!("Zimmer {} existiert bereits", number.trim()));
        }
        let used: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE room_id=? AND status IN ('option','tentative','definite','checked_in')",
            [id],
            |r| r.get(0),
        )?;
        let old_cat: i64 = self.conn.query_row("SELECT category_id FROM rooms WHERE id=?", [id], |r| r.get(0))?;
        if used > 0 && old_cat != category_id {
            return invalid("Kategorie kann nicht geändert werden, solange offene Reservierungen das Zimmer nutzen");
        }
        self.conn.execute("UPDATE rooms SET number=?,category_id=?,floor=? WHERE id=?", params![number.trim(), category_id, floor, id])?;
        Ok(())
    }
    pub fn delete_room(&self, id: i64) -> Result<()> {
        let used: i64 = self.conn.query_row("SELECT COUNT(*) FROM reservations WHERE room_id=?", [id], |r| r.get(0))?;
        if used > 0 {
            return invalid("Zimmer hat Reservierungen. Bitte stattdessen sperren (Housekeeping)");
        }
        self.conn.execute("DELETE FROM room_links WHERE a=?1 OR b=?1", [id])?;
        self.conn.execute("DELETE FROM rooms WHERE id=?", [id])?;
        self.log("Zimmer", &format!("gelöscht: {id}"));
        Ok(())
    }
    pub fn rooms(&self) -> Result<Vec<Room>> {
        let mut s = self.conn.prepare("SELECT id,number,category_id,floor,hk FROM rooms ORDER BY floor, CAST(number AS INTEGER), number")?;
        let v = s
            .query_map([], |r| {
                Ok(Room {
                    id: r.get(0)?,
                    number: r.get(1)?,
                    category_id: r.get(2)?,
                    floor: r.get(3)?,
                    hk: Housekeeping::from_code(&r.get::<_, String>(4)?),
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn set_housekeeping(&self, room_id: i64, hk: Housekeeping) -> Result<()> {
        self.conn.execute("UPDATE rooms SET hk=? WHERE id=?", params![hk.code(), room_id])?;
        Ok(())
    }

    // ------------------------------------------------ Gäste

    pub fn save_guest(&self, g: &Guest) -> Result<i64> {
        if g.last_name.trim().is_empty() {
            return invalid("Nachname fehlt");
        }
        let nat = if g.nationality.trim().is_empty() { "DE" } else { g.nationality.trim() };
        let consent_at = if g.consent_marketing && g.consent_at.is_empty() {
            Local::now().format("%Y-%m-%d %H:%M").to_string()
        } else {
            g.consent_at.clone()
        };
        let m = &g.mail;
        let i = &g.ind;
        let id = if g.id == 0 {
            self.conn.execute(
                "INSERT INTO guests(last_name,first_name,company,email,phone,street,zip,city,country,notes,birthdate,nationality,id_number,
                   mail1,mail2,mail3,mail4,mail5,ind1,ind2,ind3,ind4,ind5,special_price_cents,color,protected_notes,consent_marketing,consent_at)
                 VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
                params![
                    g.last_name.trim(), g.first_name.trim(), g.company, g.email, g.phone, g.street, g.zip, g.city, g.country, g.notes,
                    g.birthdate, nat, g.id_number, m[0], m[1], m[2], m[3], m[4], i[0], i[1], i[2], i[3], i[4],
                    g.special_price_cents, g.color, g.protected_notes, g.consent_marketing as i64, consent_at
                ],
            )?;
            let id = self.conn.last_insert_rowid();
            self.log("Gast", &format!("angelegt: {}", g.display()));
            id
        } else {
            self.conn.execute(
                "UPDATE guests SET last_name=?,first_name=?,company=?,email=?,phone=?,street=?,zip=?,city=?,country=?,notes=?,birthdate=?,
                   nationality=?,id_number=?,mail1=?,mail2=?,mail3=?,mail4=?,mail5=?,ind1=?,ind2=?,ind3=?,ind4=?,ind5=?,
                   special_price_cents=?,color=?,protected_notes=?,consent_marketing=?,consent_at=? WHERE id=?",
                params![
                    g.last_name.trim(), g.first_name.trim(), g.company, g.email, g.phone, g.street, g.zip, g.city, g.country, g.notes,
                    g.birthdate, nat, g.id_number, m[0], m[1], m[2], m[3], m[4], i[0], i[1], i[2], i[3], i[4],
                    g.special_price_cents, g.color, g.protected_notes, g.consent_marketing as i64, consent_at, g.id
                ],
            )?;
            self.log("Gast", &format!("geändert: {}", g.display()));
            g.id
        };
        self.learn_zip(&g.zip, &g.country, &g.city);
        Ok(id)
    }
    pub fn guests(&self, filter: &str) -> Result<Vec<Guest>> {
        let like = format!("%{}%", filter.trim());
        let mut s = self.conn.prepare(&format!(
            "SELECT {GUEST_COLS} FROM guests
             WHERE anonymized=0 AND (last_name LIKE ?1 OR first_name LIKE ?1 OR company LIKE ?1 OR city LIKE ?1 OR email LIKE ?1)
             ORDER BY last_name COLLATE NOCASE, first_name COLLATE NOCASE LIMIT 500"
        ))?;
        let v = s.query_map([like], map_guest)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn guest(&self, id: i64) -> Result<Option<Guest>> {
        Ok(self.conn.query_row(&format!("SELECT {GUEST_COLS} FROM guests WHERE id=?"), [id], map_guest).optional()?)
    }
    pub fn guest_stays(&self, guest_id: i64) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!("SELECT {RES_COLS} FROM reservations WHERE guest_id=? OR booker_id=? ORDER BY arrival DESC"))?;
        let v = s.query_map([guest_id, guest_id], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_guest(&self, id: i64) -> Result<()> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM reservations WHERE guest_id=?1 OR booker_id=?1", [id], |r| r.get(0))?;
        if n > 0 {
            return invalid("Gast hat Reservierungen und kann nicht gelöscht werden");
        }
        self.conn.execute("DELETE FROM guest_links WHERE guest_id=?1 OR other_id=?1", [id])?;
        self.conn.execute("DELETE FROM guests WHERE id=?", [id])?;
        self.log("Gast", &format!("gelöscht: {id}"));
        Ok(())
    }
    /// Führt Dublette `remove` in `keep` zusammen: alle Aufenthalte wandern zu `keep`.
    pub fn merge_guests(&mut self, keep: i64, remove: i64) -> Result<()> {
        if keep == remove {
            return invalid("Bitte zwei verschiedene Gäste wählen");
        }
        if self.guest(keep)?.is_none() || self.guest(remove)?.is_none() {
            return missing("Gast");
        }
        let tx = self.conn.transaction()?;
        tx.execute("UPDATE reservations SET guest_id=? WHERE guest_id=?", params![keep, remove])?;
        tx.execute("UPDATE reservations SET booker_id=? WHERE booker_id=?", params![keep, remove])?;
        tx.execute("UPDATE billing_windows SET guest_id=? WHERE guest_id=?", params![keep, remove])?;
        tx.execute("DELETE FROM guest_links WHERE guest_id=?1 OR other_id=?1", [remove])?;
        tx.execute("UPDATE correspondences SET guest_id=? WHERE guest_id=?", params![keep, remove])?;
        tx.execute("UPDATE consent_log SET guest_id=? WHERE guest_id=?", params![keep, remove])?;
        tx.execute("DELETE FROM guests WHERE id=?", [remove])?;
        tx.commit()?;
        self.log("Gast", &format!("zusammengeführt: {remove} → {keep}"));
        Ok(())
    }

    // ------------------------------------------------ Reservierungen

    pub fn reservation(&self, id: i64) -> Result<Option<Reservation>> {
        Ok(self.conn.query_row(&format!("SELECT {RES_COLS} FROM reservations WHERE id=?"), [id], map_res).optional()?)
    }

    /// Alle Reservierungen, die [from, to) berühren und Kapazität belegen.
    pub fn reservations_in_range(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT {RES_COLS} FROM reservations WHERE status NOT IN ('cancelled','no_show') AND arrival<? AND departure>? ORDER BY arrival"
        ))?;
        let v = s.query_map([to.to_string(), from.to_string()], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Reservierungsliste, optional gefiltert nach Gastname, Firma, Code oder Nummer.
    pub fn search_reservations(&self, text: &str, include_closed: bool) -> Result<Vec<Reservation>> {
        let like = format!("%{}%", text.trim());
        let id: i64 = text.trim().parse().unwrap_or(-1);
        let closed = if include_closed { "" } else { "AND r.status NOT IN ('cancelled','checked_out','no_show')" };
        let cols: Vec<String> = RES_COLS.split(',').map(|c| format!("r.{c}")).collect();
        let mut s = self.conn.prepare(&format!(
            "SELECT {} FROM reservations r JOIN guests g ON g.id=r.guest_id LEFT JOIN guests b ON b.id=r.booker_id
             WHERE (g.last_name LIKE ?1 OR g.first_name LIKE ?1 OR g.company LIKE ?1 OR b.company LIKE ?1 OR b.last_name LIKE ?1
                    OR r.res_code LIKE ?1 OR r.id=?2) {closed}
             ORDER BY r.arrival DESC, r.id DESC LIMIT 1000",
            cols.join(",")
        ))?;
        let v = s.query_map(params![like, id], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Ist das Zimmer in [arr, dep) frei? `ignore` blendet eine Reservierung aus (beim Ändern).
    pub fn room_free(&self, room_id: i64, arr: NaiveDate, dep: NaiveDate, ignore: Option<i64>) -> Result<bool> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE room_id=?1 AND status NOT IN ('cancelled','no_show')
             AND arrival<?3 AND departure>?2 AND id<>?4",
            params![room_id, arr.to_string(), dep.to_string(), ignore.unwrap_or(-1)],
            |r| r.get(0),
        )?;
        let ooo: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE id=? AND hk='ooo'", [room_id], |r| r.get(0))?;
        Ok(n == 0 && ooo == 0)
    }

    /// Freie Zimmer einer Kategorie im Zeitraum (Spitzenwert über alle Nächte), nach Abzug gehaltener Kontingente.
    pub fn free_in_category(&self, category_id: i64, arr: NaiveDate, dep: NaiveDate, ignore: Option<i64>) -> Result<i64> {
        let total: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE category_id=? AND hk<>'ooo'", [category_id], |r| r.get(0))?;
        let today = Local::now().date_naive();
        let mut worst = 0;
        let mut day = arr;
        while day < dep {
            let used: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM reservations WHERE category_id=?1 AND status NOT IN ('cancelled','no_show')
                 AND allotment_id IS NULL AND arrival<=?2 AND departure>?2 AND id<>?3",
                params![category_id, day.to_string(), ignore.unwrap_or(-1)],
                |r| r.get(0),
            )?;
            worst = worst.max(used + self.held_allotments(category_id, day, today)?);
            day += Duration::days(1);
        }
        Ok(total - worst)
    }

    /// Anzahl Zimmer, die Kontingente am Tag für sich halten (nicht freigegeben).
    pub(crate) fn held_allotments(&self, category_id: i64, day: NaiveDate, today: NaiveDate) -> Result<i64> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(rooms),0) FROM allotments WHERE category_id=?1 AND from_date<=?2 AND to_date>?2
             AND (release_date='' OR release_date>=?3)",
            params![category_id, day.to_string(), today.to_string()],
            |r| r.get(0),
        )?)
    }

    fn validate(&self, n: &NewReservation, ignore: Option<i64>) -> Result<()> {
        if n.departure <= n.arrival {
            return invalid("Abreise muss nach der Anreise liegen");
        }
        if n.adults < 1 {
            return invalid("Mindestens 1 Person");
        }
        if n.rate_cents < 0 {
            return invalid("Preis darf nicht negativ sein");
        }
        if self.guest(n.guest_id)?.is_none() {
            return invalid("Bitte einen Gast wählen");
        }
        if let Some(b) = n.booker_id {
            if self.guest(b)?.is_none() {
                return invalid("Besteller nicht gefunden");
            }
        }
        if let Some(room) = n.room_id {
            let cat: Option<i64> = self.conn.query_row("SELECT category_id FROM rooms WHERE id=?", [room], |r| r.get(0)).optional()?;
            match cat {
                None => return missing("Zimmer"),
                Some(c) if c != n.category_id => return invalid("Zimmer gehört zu einer anderen Kategorie"),
                _ => {}
            }
            if !self.room_free(room, n.arrival, n.departure, ignore)? {
                return invalid("Zimmer ist im gewählten Zeitraum nicht frei");
            }
        }
        let (rm, ro) = self.codes_required()?;
        if rm && n.market_code.trim().is_empty() {
            return invalid("Marktsegment ist Pflicht");
        }
        if ro && n.origin_code.trim().is_empty() {
            return invalid("Herkunftscode ist Pflicht");
        }
        if !n.status.blocks() {
            return Ok(());
        }
        match n.allotment_id {
            Some(a) => self.check_allotment(a, n, ignore)?,
            None => {
                if self.free_in_category(n.category_id, n.arrival, n.departure, ignore)? <= 0 {
                    return invalid("Keine freie Kapazität in dieser Kategorie");
                }
            }
        }
        Ok(())
    }

    pub fn create_reservation(&self, n: &NewReservation) -> Result<i64> {
        self.validate(n, None)?;
        self.conn.execute(
            "INSERT INTO reservations(guest_id,room_id,category_id,arrival,departure,adults,status,rate_cents,breakfast,note,companions,tax_exempt,
               booker_id,checkin_note,checkout_note,price_code,market_code,origin_code,group_id,allotment_id,option_until,res_code,invoice_text)
             VALUES(?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?,?)",
            params![
                n.guest_id, n.room_id, n.category_id, n.arrival.to_string(), n.departure.to_string(), n.adults, n.status.code(),
                n.rate_cents, n.breakfast as i64, n.note, n.companions, n.tax_exempt as i64, n.booker_id, n.checkin_note,
                n.checkout_note, n.price_code, n.market_code, n.origin_code, n.group_id, n.allotment_id,
                n.option_until.map(|d| d.to_string()).unwrap_or_default(), n.res_code, n.invoice_text
            ],
        )?;
        let id = self.conn.last_insert_rowid();
        if let Some(b) = n.booker_id {
            // Rechnung 2 geht automatisch an den Besteller (Firma)
            self.set_billing_window(id, 2, Some(b), "", "")?;
            for k in ["lodging", "breakfast", "citytax"] {
                self.set_billing_rule(id, k, 2)?;
            }
        }
        self.log_res("Reservierung", &format!("{id} angelegt ({} – {})", n.arrival, n.departure), Some(id));
        Ok(id)
    }

    /// Ändert Daten, Zimmer, Preis usw. Bei eingecheckten Gästen werden offene Auto-Buchungen neu berechnet.
    pub fn update_reservation(&self, id: i64, n: &NewReservation, today: NaiveDate) -> Result<()> {
        let old = self.reservation(id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        if matches!(old.status, Status::CheckedOut | Status::Cancelled | Status::NoShow) {
            return invalid("Abgeschlossene oder stornierte Reservierungen können nicht geändert werden");
        }
        if old.status == Status::CheckedIn && n.arrival != old.arrival {
            return invalid("Die Anreise eines eingecheckten Gastes kann nicht geändert werden");
        }
        let mut chk = n.clone();
        chk.status = old.status;
        self.validate(&chk, Some(id))?;
        self.conn.execute(
            "UPDATE reservations SET guest_id=?,room_id=?,category_id=?,arrival=?,departure=?,adults=?,rate_cents=?,breakfast=?,note=?,
               companions=?,tax_exempt=?,booker_id=?,checkin_note=?,checkout_note=?,price_code=?,market_code=?,origin_code=?,group_id=?,
               allotment_id=?,option_until=?,res_code=?,invoice_text=? WHERE id=?",
            params![
                n.guest_id, n.room_id, n.category_id, n.arrival.to_string(), n.departure.to_string(), n.adults, n.rate_cents,
                n.breakfast as i64, n.note, n.companions, n.tax_exempt as i64, n.booker_id, n.checkin_note, n.checkout_note,
                n.price_code, n.market_code, n.origin_code, n.group_id, n.allotment_id,
                n.option_until.map(|d| d.to_string()).unwrap_or_default(), n.res_code, n.invoice_text, id
            ],
        )?;
        if old.status == Status::CheckedIn {
            self.refresh_auto_postings(id, today)?;
        }
        self.log_res("Reservierung", &format!("{id} geändert"), Some(id));
        Ok(())
    }

    pub fn assign_room(&self, res_id: i64, room_id: i64) -> Result<()> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        let mut n = NewReservation::from(&r);
        n.room_id = Some(room_id);
        self.update_reservation(res_id, &n, Local::now().date_naive())
    }

    pub fn set_status(&self, res_id: i64, st: Status) -> Result<()> {
        self.conn.execute("UPDATE reservations SET status=? WHERE id=?", params![st.code(), res_id])?;
        self.log_res("Reservierung", &format!("{res_id} → {}", st.label()), Some(res_id));
        Ok(())
    }

    pub fn cancel_reservation(&self, res_id: i64) -> Result<()> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        if !r.status.is_open() {
            return invalid("Nur offene Reservierungen können storniert werden");
        }
        let any: i64 = self.conn.query_row("SELECT COUNT(*) FROM invoices WHERE reservation_id=?", [res_id], |x| x.get(0))?;
        if any > 0 {
            return invalid("Es existieren Rechnungen zu dieser Reservierung");
        }
        let paid = totals(&self.postings(res_id)?).payments;
        if paid != 0 {
            return invalid(format!("Es wurden {} angezahlt. Bitte Anzahlung zuerst zurückbuchen", euro(paid)));
        }
        self.set_status(res_id, Status::Cancelled)
    }

    /// Gast ist nicht angereist: Kapazität wird frei. Optional Gebühr (Brutto, 7 % Logis) auf das Folio.
    pub fn mark_no_show(&self, res_id: i64, fee_cents: i64, today: NaiveDate) -> Result<()> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        if !r.status.is_open() {
            return invalid("Nur offene Reservierungen können als nicht angereist markiert werden");
        }
        if fee_cents > 0 {
            self.conn.execute(
                "INSERT INTO postings(reservation_id,date,kind,text,qty,unit_cents,vat) VALUES(?,?,?,?,1,?,?)",
                params![res_id, today.to_string(), "extra", "No-Show-Gebühr", fee_cents, VAT_LODGING],
            )?;
        }
        self.set_status(res_id, Status::NoShow)
    }

    pub fn check_in(&self, res_id: i64, today: NaiveDate) -> Result<()> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        if !r.status.is_open() {
            return invalid("Nur offene Reservierungen können einchecken");
        }
        if r.arrival > today {
            return invalid("Die Anreise liegt in der Zukunft");
        }
        let Some(room) = r.room_id else { return invalid("Bitte zuerst ein Zimmer zuweisen") };
        let hk: String = self.conn.query_row("SELECT hk FROM rooms WHERE id=?", [room], |x| x.get(0))?;
        match hk.as_str() {
            "dirty" => return invalid("Zimmer ist noch nicht gereinigt"),
            "ooo" => return invalid("Zimmer ist gesperrt"),
            _ => {}
        }
        self.set_status(res_id, Status::CheckedIn)?;
        self.post_lodging(res_id, today)?;
        Ok(())
    }

    /// Check-out: alle Rechnungsfenster müssen abgerechnet und ausgeglichen sein.
    pub fn check_out(&self, res_id: i64, today: NaiveDate) -> Result<()> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        if r.status != Status::CheckedIn {
            return invalid("Nur eingecheckte Gäste können auschecken");
        }
        self.post_lodging(res_id, today)?;
        // Positionen auf Gruppenrechnungen werden über die Gruppe abgerechnet
        let group_inv: Vec<i64> = self.invoices_on_group_for(res_id)?;
        let postings: Vec<Posting> =
            self.postings(res_id)?.into_iter().filter(|p| p.invoice_id.map(|i| !group_inv.contains(&i)).unwrap_or(true)).collect();
        if postings.iter().any(|p| p.invoice_id.is_none() && p.kind != "payment") {
            return invalid("Es gibt noch nicht abgerechnete Positionen. Bitte Rechnung erstellen");
        }
        for w in 1..=3 {
            let open = totals(&postings.iter().filter(|p| p.window == w).cloned().collect::<Vec<_>>()).open;
            if open != 0 {
                return invalid(format!("Rechnungsfenster {w}: offener Saldo {}. Bitte Zahlung buchen", euro(open)));
            }
        }
        self.set_status(res_id, Status::CheckedOut)?;
        if let Some(room) = r.room_id {
            self.set_housekeeping(room, Housekeeping::Dirty)?;
        }
        Ok(())
    }

    fn invoices_on_group_for(&self, res_id: i64) -> Result<Vec<i64>> {
        let mut s = self.conn.prepare(
            "SELECT DISTINCT i.id FROM invoices i JOIN postings p ON p.invoice_id=i.id WHERE p.reservation_id=? AND i.group_id IS NOT NULL",
        )?;
        let v = s.query_map([res_id], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    // ------------------------------------------------ Auswertungen

    pub fn occupancy_on(&self, day: NaiveDate) -> Result<(i64, i64)> {
        let total: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE hk<>'ooo'", [], |r| r.get(0))?;
        let occ: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM reservations WHERE status IN ('definite','tentative','option','checked_in','checked_out')
             AND arrival<=?1 AND departure>?1",
            [day.to_string()],
            |r| r.get(0),
        )?;
        Ok((occ, total))
    }
    pub fn arrivals_on(&self, day: NaiveDate) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT {RES_COLS} FROM reservations WHERE arrival=? AND status IN ('definite','tentative','option','checked_in')"
        ))?;
        let v = s.query_map([day.to_string()], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn departures_on(&self, day: NaiveDate) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT {RES_COLS} FROM reservations WHERE departure=? AND status IN ('checked_in','checked_out')"
        ))?;
        let v = s.query_map([day.to_string()], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn inhouse(&self) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!("SELECT {RES_COLS} FROM reservations WHERE status='checked_in' ORDER BY departure"))?;
        let v = s.query_map([], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Tageswerte für [from, to). Belegung zählt Definitiv, Eingecheckt, Ausgecheckt (keine Optionen).
    pub fn daily_stats(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<DayStat>> {
        let available: i64 = self.conn.query_row("SELECT COUNT(*) FROM rooms WHERE hk<>'ooo'", [], |r| r.get(0))?;
        let mut v = vec![];
        let mut day = from;
        while day < to {
            let (occ, persons): (i64, i64) = self.conn.query_row(
                "SELECT COUNT(*), COALESCE(SUM(adults),0) FROM reservations
                 WHERE status IN ('definite','checked_in','checked_out') AND arrival<=?1 AND departure>?1",
                [day.to_string()],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let net: i64 = self.conn.query_row(
                "SELECT COALESCE(SUM(CAST(ROUND(qty*unit_cents*100.0/(100+vat)) AS INTEGER)),0) FROM postings
                 WHERE kind='lodging' AND date=?",
                [day.to_string()],
                |r| r.get(0),
            )?;
            v.push(DayStat { date: day, occupied: occ, available, persons, lodging_net_cents: net });
            day += Duration::days(1);
        }
        Ok(v)
    }

    /// Umsatz je Steuersatz (Leistungsdatum in [from, to]).
    pub fn revenue_by_vat(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<VatLine>> {
        let mut s = self.conn.prepare(
            "SELECT vat, SUM(qty*unit_cents) FROM postings WHERE kind<>'payment' AND date>=? AND date<=? GROUP BY vat ORDER BY vat",
        )?;
        let v = s
            .query_map([from.to_string(), to.to_string()], |r| Ok(VatLine::from_gross(r.get(0)?, r.get(1)?)))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn revenue_by_kind(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<(String, i64)>> {
        let mut s = self.conn.prepare(
            "SELECT kind, SUM(qty*unit_cents) FROM postings WHERE kind<>'payment' AND date>=? AND date<=? GROUP BY kind ORDER BY kind",
        )?;
        let v = s.query_map([from.to_string(), to.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn payments_by_method(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<(String, i64)>> {
        let mut s = self.conn.prepare(
            "SELECT text, SUM(-qty*unit_cents) FROM postings WHERE kind='payment' AND date>=? AND date<=? GROUP BY text ORDER BY text",
        )?;
        let v = s.query_map([from.to_string(), to.to_string()], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    // ------------------------------------------------ Backup und Datenpflege

    /// Konsistente Kopie der Datenbank (auch während des Betriebs).
    pub fn backup_to(&self, path: &str) -> Result<()> {
        if std::path::Path::new(path).exists() {
            return invalid("Zieldatei existiert bereits");
        }
        if let Some(dir) = std::path::Path::new(path).parent() {
            std::fs::create_dir_all(dir)?;
        }
        self.conn.execute_batch(&format!("VACUUM INTO '{}'", path.replace('\'', "''")))?;
        self.log("Backup", path);
        Ok(())
    }

    /// Datenpflege: Integritätsprüfung, Fremdschlüsselprüfung, Neuindizierung, Optimierung.
    pub fn maintenance(&self) -> Result<Vec<String>> {
        let mut out = vec![];
        let ic: String = self.conn.query_row("PRAGMA integrity_check", [], |r| r.get(0))?;
        out.push(format!("Integritätsprüfung: {ic}"));
        let mut s = self.conn.prepare("PRAGMA foreign_key_check")?;
        let n = s.query_map([], |_| Ok(()))?.count();
        out.push(if n == 0 { "Verknüpfungen: in Ordnung".to_string() } else { format!("Verknüpfungen: {n} Fehler gefunden") });
        drop(s);
        self.conn.execute_batch("REINDEX; ANALYZE; PRAGMA optimize;")?;
        out.push("Indizes neu aufgebaut und Statistiken aktualisiert".into());
        self.log("Datenpflege", &out.join("; "));
        Ok(out)
    }
}
