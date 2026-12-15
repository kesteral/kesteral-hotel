//! Tagungsbereich: Konferenzräume mit Raumteilung, Veranstaltungen mit Von/Bis-Uhrzeit, Tages-/Wochenplan.

use crate::db::*;
use crate::model::*;
use chrono::NaiveDate;
use rusqlite::params;

impl Db {
    pub fn save_meeting_room(&self, m: &MeetingRoom) -> Result<i64> {
        if m.name.trim().is_empty() {
            return invalid("Raumname fehlt");
        }
        if m.parent_id == Some(m.id) && m.id != 0 {
            return invalid("Ein Raum kann nicht Teil von sich selbst sein");
        }
        if m.id == 0 {
            self.conn.execute(
                "INSERT INTO meeting_rooms(name,capacity,parent_id,price_cents) VALUES(?,?,?,?)",
                params![m.name.trim(), m.capacity, m.parent_id, m.price_cents],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "UPDATE meeting_rooms SET name=?,capacity=?,parent_id=?,price_cents=? WHERE id=?",
                params![m.name.trim(), m.capacity, m.parent_id, m.price_cents, m.id],
            )?;
            Ok(m.id)
        }
    }
    pub fn meeting_rooms(&self) -> Result<Vec<MeetingRoom>> {
        let mut s = self.conn.prepare("SELECT id,name,capacity,parent_id,price_cents FROM meeting_rooms ORDER BY COALESCE(parent_id,id), id")?;
        let v = s
            .query_map([], |r| Ok(MeetingRoom { id: r.get(0)?, name: r.get(1)?, capacity: r.get(2)?, parent_id: r.get(3)?, price_cents: r.get(4)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_meeting_room(&self, id: i64) -> Result<()> {
        let n: i64 = self.conn.query_row("SELECT COUNT(*) FROM events WHERE room_id=?", [id], |r| r.get(0))?;
        let k: i64 = self.conn.query_row("SELECT COUNT(*) FROM meeting_rooms WHERE parent_id=?", [id], |r| r.get(0))?;
        if n > 0 || k > 0 {
            return invalid("Raum hat Veranstaltungen oder Teilräume");
        }
        self.conn.execute("DELETE FROM meeting_rooms WHERE id=?", [id])?;
        Ok(())
    }
    /// Räume, die mit `room` kollidieren: der Raum selbst, sein Gesamtraum und seine Teilräume.
    fn conflicting_rooms(&self, room: i64) -> Result<Vec<i64>> {
        let all = self.meeting_rooms()?;
        let mut v = vec![room];
        if let Some(p) = all.iter().find(|m| m.id == room).and_then(|m| m.parent_id) {
            v.push(p);
        }
        v.extend(all.iter().filter(|m| m.parent_id == Some(room)).map(|m| m.id));
        Ok(v)
    }
    pub fn save_event(&self, e: &Event) -> Result<i64> {
        if e.title.trim().is_empty() {
            return invalid("Titel fehlt");
        }
        let t = |s: &str| chrono::NaiveTime::parse_from_str(s.trim(), "%H:%M").ok();
        let (Some(a), Some(b)) = (t(&e.from_time), t(&e.to_time)) else { return invalid("Uhrzeiten bitte als HH:MM") };
        if b <= a {
            return invalid("Ende muss nach dem Beginn liegen");
        }
        if e.status != "cancelled" {
            for r in self.conflicting_rooms(e.room_id)? {
                let n: i64 = self.conn.query_row(
                    "SELECT COUNT(*) FROM events WHERE room_id=? AND date=? AND status<>'cancelled' AND from_time<? AND to_time>? AND id<>?",
                    params![r, e.date.to_string(), e.to_time.trim(), e.from_time.trim(), e.id],
                    |x| x.get(0),
                )?;
                if n > 0 {
                    return invalid("Der Raum (oder ein Teil-/Gesamtraum) ist zu dieser Zeit belegt");
                }
            }
        }
        if e.id == 0 {
            self.conn.execute(
                "INSERT INTO events(guest_id,room_id,date,from_time,to_time,title,persons,status,price_cents,note,reservation_id) VALUES(?,?,?,?,?,?,?,?,?,?,?)",
                params![e.guest_id, e.room_id, e.date.to_string(), e.from_time.trim(), e.to_time.trim(), e.title.trim(), e.persons, e.status, e.price_cents, e.note, e.reservation_id],
            )?;
            let id = self.conn.last_insert_rowid();
            self.log("Veranstaltung", &format!("angelegt: {} am {}", e.title, e.date));
            Ok(id)
        } else {
            self.conn.execute(
                "UPDATE events SET guest_id=?,room_id=?,date=?,from_time=?,to_time=?,title=?,persons=?,status=?,price_cents=?,note=?,reservation_id=? WHERE id=?",
                params![e.guest_id, e.room_id, e.date.to_string(), e.from_time.trim(), e.to_time.trim(), e.title.trim(), e.persons, e.status, e.price_cents, e.note, e.reservation_id, e.id],
            )?;
            Ok(e.id)
        }
    }
    pub fn events(&self, from: NaiveDate, to: NaiveDate) -> Result<Vec<Event>> {
        let mut s = self.conn.prepare(
            "SELECT id,guest_id,room_id,date,from_time,to_time,title,persons,status,price_cents,note,reservation_id FROM events
             WHERE date>=? AND date<? ORDER BY date, from_time",
        )?;
        let v = s
            .query_map([from.to_string(), to.to_string()], |r| {
                Ok(Event {
                    id: r.get(0)?,
                    guest_id: r.get(1)?,
                    room_id: r.get(2)?,
                    date: d(r.get(3)?),
                    from_time: r.get(4)?,
                    to_time: r.get(5)?,
                    title: r.get(6)?,
                    persons: r.get(7)?,
                    status: r.get(8)?,
                    price_cents: r.get(9)?,
                    note: r.get(10)?,
                    reservation_id: r.get(11)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    /// Raummiete einer Veranstaltung auf das Folio einer Reservierung buchen (19 %).
    pub fn bill_event(&self, event_id: i64) -> Result<i64> {
        let e = self
            .events(NaiveDate::MIN, NaiveDate::MAX)?
            .into_iter()
            .find(|x| x.id == event_id)
            .ok_or_else(|| Error::Invalid("Veranstaltung nicht gefunden".into()))?;
        let Some(res) = e.reservation_id else { return invalid("Bitte die Veranstaltung zuerst einer Reservierung zuordnen") };
        if e.price_cents <= 0 {
            return invalid("Kein Preis hinterlegt");
        }
        let room = self.meeting_rooms()?.into_iter().find(|m| m.id == e.room_id).map(|m| m.name).unwrap_or_default();
        self.add_posting(res, e.date, "extra", &format!("Raummiete {room}: {}", e.title), 1, e.price_cents, VAT_STANDARD)
    }
}
