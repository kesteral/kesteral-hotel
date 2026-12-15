//! Kommunikation: Nachrichten für Zimmer/Gäste, Terminverwaltung, Notizblock/Übergabebuch mit Archiv,
//! Korrespondenz-Historie, Vorlagen (mehrsprachig) mit Platzhaltern.

use crate::db::*;
use crate::model::*;
use chrono::{Local, NaiveDate};
use rusqlite::params;

impl Db {
    // ------------------------------------------------ Nachrichten

    pub fn add_message(&self, res_id: Option<i64>, text: &str) -> Result<i64> {
        if text.trim().is_empty() {
            return invalid("Nachricht ist leer");
        }
        self.conn.execute(
            "INSERT INTO messages(reservation_id,text,created) VALUES(?,?,?)",
            params![res_id, text.trim(), Local::now().format("%Y-%m-%d %H:%M").to_string()],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn messages(&self, res_id: Option<i64>, only_open: bool) -> Result<Vec<Message>> {
        let mut sql = "SELECT id,reservation_id,text,created,done FROM messages WHERE 1=1".to_string();
        if res_id.is_some() {
            sql += " AND reservation_id=?1";
        }
        if only_open {
            sql += " AND done=0";
        }
        sql += " ORDER BY id DESC LIMIT 500";
        let mut s = self.conn.prepare(&sql)?;
        let map = |r: &rusqlite::Row| {
            Ok(Message { id: r.get(0)?, reservation_id: r.get(1)?, text: r.get(2)?, created: r.get(3)?, done: r.get::<_, i64>(4)? != 0 })
        };
        let v = match res_id {
            Some(id) => s.query_map([id], map)?.collect::<std::result::Result<_, _>>()?,
            None => s.query_map([], map)?.collect::<std::result::Result<_, _>>()?,
        };
        Ok(v)
    }
    pub fn set_message_done(&self, id: i64, done: bool) -> Result<()> {
        self.conn.execute("UPDATE messages SET done=? WHERE id=?", params![done as i64, id])?;
        Ok(())
    }

    // ------------------------------------------------ Termine (minutengenaue Erinnerung)

    /// `due` im Format JJJJ-MM-TT HH:MM.
    pub fn add_appointment(&self, due: &str, text: &str) -> Result<i64> {
        if chrono::NaiveDateTime::parse_from_str(due.trim(), "%Y-%m-%d %H:%M").is_err() {
            return invalid("Zeitpunkt bitte als JJJJ-MM-TT HH:MM");
        }
        if text.trim().is_empty() {
            return invalid("Text fehlt");
        }
        self.conn.execute("INSERT INTO appointments(due,text) VALUES(?,?)", params![due.trim(), text.trim()])?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn appointments(&self, only_open: bool) -> Result<Vec<Appointment>> {
        let mut s = self.conn.prepare(&format!(
            "SELECT id,due,text,done FROM appointments {} ORDER BY due LIMIT 500",
            if only_open { "WHERE done=0" } else { "" }
        ))?;
        let v = s
            .query_map([], |r| Ok(Appointment { id: r.get(0)?, due: r.get(1)?, text: r.get(2)?, done: r.get::<_, i64>(3)? != 0 }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Fällige, nicht erledigte Termine zum Zeitpunkt `now` (JJJJ-MM-TT HH:MM).
    pub fn due_appointments(&self, now: &str) -> Result<Vec<Appointment>> {
        Ok(self.appointments(true)?.into_iter().filter(|a| a.due.as_str() <= now).collect())
    }
    pub fn set_appointment_done(&self, id: i64) -> Result<()> {
        self.conn.execute("UPDATE appointments SET done=1 WHERE id=?", [id])?;
        Ok(())
    }

    // ------------------------------------------------ Notizblock / Übergabebuch

    pub fn add_note(&self, text: &str) -> Result<()> {
        if text.trim().is_empty() {
            return invalid("Notiz ist leer");
        }
        let user = self.setting("current_user")?.unwrap_or_default();
        self.conn.execute(
            "INSERT INTO notebook(ts,user,text) VALUES(?,?,?)",
            params![Local::now().format("%Y-%m-%d %H:%M").to_string(), user, text.trim()],
        )?;
        Ok(())
    }
    /// (id, Zeit, Benutzer, Text)
    pub fn notes(&self, archived: bool) -> Result<Vec<(i64, String, String, String)>> {
        let mut s = self.conn.prepare("SELECT id,ts,user,text FROM notebook WHERE archived=? ORDER BY id DESC LIMIT 1000")?;
        let v = s.query_map([archived as i64], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn archive_note(&self, id: i64) -> Result<()> {
        self.conn.execute("UPDATE notebook SET archived=1 WHERE id=?", [id])?;
        Ok(())
    }

    // ------------------------------------------------ Korrespondenz-Historie

    pub fn add_correspondence(&self, guest_id: Option<i64>, res_id: Option<i64>, kind: &str, subject: &str, body: &str, path: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO correspondences(guest_id,reservation_id,ts,kind,subject,body,path) VALUES(?,?,?,?,?,?,?)",
            params![guest_id, res_id, Local::now().format("%Y-%m-%d %H:%M").to_string(), kind, subject, body, path],
        )?;
        Ok(self.conn.last_insert_rowid())
    }
    pub fn correspondences(&self, guest_id: Option<i64>, res_id: Option<i64>) -> Result<Vec<Correspondence>> {
        let mut s = self.conn.prepare(
            "SELECT id,guest_id,reservation_id,ts,kind,subject,body,path FROM correspondences
             WHERE (?1 IS NULL OR guest_id=?1) AND (?2 IS NULL OR reservation_id=?2) ORDER BY id DESC LIMIT 500",
        )?;
        let v = s
            .query_map(params![guest_id, res_id], |r| {
                Ok(Correspondence {
                    id: r.get(0)?,
                    guest_id: r.get(1)?,
                    reservation_id: r.get(2)?,
                    ts: r.get(3)?,
                    kind: r.get(4)?,
                    subject: r.get(5)?,
                    body: r.get(6)?,
                    path: r.get(7)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    // ------------------------------------------------ Vorlagen

    pub fn save_template(&self, t: &Template) -> Result<i64> {
        if t.name.trim().is_empty() {
            return invalid("Name der Vorlage fehlt");
        }
        if t.id == 0 {
            self.conn.execute(
                "INSERT INTO templates(name,lang,subject,body) VALUES(?,?,?,?)",
                params![t.name.trim(), t.lang, t.subject, t.body],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "UPDATE templates SET name=?,lang=?,subject=?,body=? WHERE id=?",
                params![t.name.trim(), t.lang, t.subject, t.body, t.id],
            )?;
            Ok(t.id)
        }
    }
    pub fn templates(&self) -> Result<Vec<Template>> {
        let mut s = self.conn.prepare("SELECT id,name,lang,subject,body FROM templates ORDER BY name, lang")?;
        let v = s
            .query_map([], |r| Ok(Template { id: r.get(0)?, name: r.get(1)?, lang: r.get(2)?, subject: r.get(3)?, body: r.get(4)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_template(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM templates WHERE id=?", [id])?;
        Ok(())
    }
    /// Legt die Standardvorlagen (Deutsch/Englisch) an, falls noch keine existieren.
    pub fn ensure_default_templates(&self) -> Result<()> {
        if !self.templates()?.is_empty() {
            return Ok(());
        }
        for t in crate::texts::default_templates() {
            self.save_template(&t)?;
        }
        Ok(())
    }
    /// Ersetzt Platzhalter wie {anrede_name}, {anreise}, {abreise}, {zimmer}, {kategorie}, {preis}, {hotel}, {nummer}.
    pub fn fill_template(&self, t: &Template, res_id: i64) -> Result<(String, String)> {
        let r = self.reservation(res_id)?.ok_or_else(|| Error::Invalid("Reservierung nicht gefunden".into()))?;
        let g = self.guest(r.guest_id)?.unwrap_or_default();
        let h = self.hotel()?;
        let room = match r.room_id {
            Some(id) => self.rooms()?.into_iter().find(|x| x.id == id).map(|x| x.number).unwrap_or_default(),
            None => String::new(),
        };
        let cat = self.categories()?.into_iter().find(|c| c.id == r.category_id).map(|c| c.name).unwrap_or_default();
        let nights = (r.departure - r.arrival).num_days();
        let fmt = |d: NaiveDate| if t.lang == "en" { d.format("%d/%m/%Y").to_string() } else { date_de(d) };
        let rep = |s: &str| {
            s.replace("{name}", &format!("{} {}", g.first_name, g.last_name).trim().to_string())
                .replace("{nachname}", &g.last_name)
                .replace("{vorname}", &g.first_name)
                .replace("{firma}", &g.company)
                .replace("{anreise}", &fmt(r.arrival))
                .replace("{abreise}", &fmt(r.departure))
                .replace("{naechte}", &nights.to_string())
                .replace("{personen}", &r.adults.to_string())
                .replace("{zimmer}", &room)
                .replace("{kategorie}", &cat)
                .replace("{preis}", &euro(r.rate_cents))
                .replace("{gesamt}", &euro(r.rate_cents * nights))
                .replace("{nummer}", &r.id.to_string())
                .replace("{hotel}", &h.name)
                .replace("{hotel_adresse}", &format!("{}, {} {}", h.street, h.zip, h.city))
                .replace("{hotel_telefon}", &h.phone)
                .replace("{hotel_email}", &h.email)
                .replace("{option_bis}", &r.option_until.map(fmt).unwrap_or_default())
        };
        Ok((rep(&t.subject), rep(&t.body)))
    }
}
