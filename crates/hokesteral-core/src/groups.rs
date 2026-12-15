//! Gruppenreservierungen: anlegen, Mitglieder, Massenänderung, Check-in, Storno, automatische Zimmerzuteilung, Gruppenrechnung.

use crate::db::*;
use crate::model::*;
use chrono::{Local, NaiveDate};
use rusqlite::{params, OptionalExtension};

impl Db {
    pub fn save_group(&self, g: &Group) -> Result<i64> {
        if g.name.trim().is_empty() {
            return invalid("Gruppenname fehlt");
        }
        if g.id == 0 {
            self.conn.execute(
                "INSERT INTO groups(name,status,remark,invoice_text,res_code,contact_guest_id,created) VALUES(?,?,?,?,?,?,?)",
                params![g.name.trim(), g.status, g.remark, g.invoice_text, g.res_code, g.contact_guest_id, Local::now().date_naive().to_string()],
            )?;
            let id = self.conn.last_insert_rowid();
            self.log("Gruppe", &format!("angelegt: {}", g.name));
            Ok(id)
        } else {
            self.conn.execute(
                "UPDATE groups SET name=?,status=?,remark=?,invoice_text=?,res_code=?,contact_guest_id=? WHERE id=?",
                params![g.name.trim(), g.status, g.remark, g.invoice_text, g.res_code, g.contact_guest_id, g.id],
            )?;
            Ok(g.id)
        }
    }
    pub fn groups(&self) -> Result<Vec<Group>> {
        let mut s = self.conn.prepare("SELECT id,name,status,remark,invoice_text,res_code,contact_guest_id FROM groups ORDER BY id DESC")?;
        let v = s.query_map([], map_group)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn group(&self, id: i64) -> Result<Option<Group>> {
        Ok(self
            .conn
            .query_row("SELECT id,name,status,remark,invoice_text,res_code,contact_guest_id FROM groups WHERE id=?", [id], map_group)
            .optional()?)
    }
    pub(crate) fn group_invoice_text(&self, gid: Option<i64>) -> Result<String> {
        Ok(match gid {
            Some(g) => self.group(g)?.map(|g| g.invoice_text).unwrap_or_default(),
            None => String::new(),
        })
    }
    pub fn group_members(&self, gid: i64) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!("SELECT {RES_COLS} FROM reservations WHERE group_id=? ORDER BY id"))?;
        let v = s.query_map([gid], map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Legt `count` Reservierungen für die Gruppe an (alle auf den Gruppenkontakt bzw. Platzhaltergast).
    pub fn create_group_block(&self, gid: i64, template: &NewReservation, count: i64) -> Result<Vec<i64>> {
        if !(1..=200).contains(&count) {
            return invalid("Anzahl Zimmer: 1 bis 200");
        }
        let g = self.group(gid)?.ok_or_else(|| Error::Invalid("Gruppe nicht gefunden".into()))?;
        if self.free_in_category(template.category_id, template.arrival, template.departure, None)? < count && template.allotment_id.is_none() {
            return invalid("Nicht genug freie Zimmer in dieser Kategorie");
        }
        let mut ids = vec![];
        for _ in 0..count {
            let mut n = template.clone();
            n.group_id = Some(gid);
            n.room_id = None;
            if n.res_code.is_empty() {
                n.res_code = g.res_code.clone();
            }
            ids.push(self.create_reservation(&n)?);
        }
        Ok(ids)
    }

    /// Massenänderung für alle oder markierte Mitglieder: Status, Bemerkung, Rechnungstext, Reservierungscode.
    pub fn group_apply(
        &self,
        gid: i64,
        only: Option<&[i64]>,
        status: Option<Status>,
        note: Option<&str>,
        invoice_text: Option<&str>,
        res_code: Option<&str>,
    ) -> Result<usize> {
        let mut n = 0;
        for r in self.group_members(gid)? {
            if only.map(|o| !o.contains(&r.id)).unwrap_or(false) || !r.status.is_open() && r.status != Status::CheckedIn {
                continue;
            }
            if let Some(st) = status {
                if r.status.is_open() && st.is_open() {
                    self.set_status(r.id, st)?;
                }
            }
            if let Some(t) = note {
                self.conn.execute("UPDATE reservations SET note=? WHERE id=?", params![t, r.id])?;
            }
            if let Some(t) = invoice_text {
                self.conn.execute("UPDATE reservations SET invoice_text=? WHERE id=?", params![t, r.id])?;
            }
            if let Some(t) = res_code {
                self.conn.execute("UPDATE reservations SET res_code=? WHERE id=?", params![t, r.id])?;
            }
            n += 1;
        }
        self.log("Gruppe", &format!("{gid}: {n} Reservierungen geändert"));
        Ok(n)
    }

    /// Automatische Zimmerzuteilung: freie, saubere Zimmer der passenden Kategorie; Verbindungszimmer bevorzugt nebeneinander.
    pub fn auto_assign_rooms(&self, res_ids: &[i64]) -> Result<usize> {
        let rooms = self.rooms()?;
        let mut n = 0;
        for id in res_ids {
            let Some(r) = self.reservation(*id)? else { continue };
            if r.room_id.is_some() || !r.status.is_open() {
                continue;
            }
            let mut candidates: Vec<&Room> =
                rooms.iter().filter(|x| x.category_id == r.category_id && x.hk != Housekeeping::OutOfOrder).collect();
            candidates.sort_by_key(|x| (x.hk != Housekeeping::Clean, x.floor, x.number.parse::<i64>().unwrap_or(i64::MAX)));
            for room in candidates {
                if self.room_free(room.id, r.arrival, r.departure, Some(r.id))? {
                    self.conn.execute("UPDATE reservations SET room_id=? WHERE id=?", params![room.id, r.id])?;
                    self.log_res("Zimmerzuteilung", &format!("automatisch Zimmer {}", room.number), Some(r.id));
                    n += 1;
                    break;
                }
            }
        }
        Ok(n)
    }

    /// Gruppen-Check-in: alle anreisenden Mitglieder mit Zimmer. Gibt (erfolgreich, Fehlermeldungen) zurück.
    pub fn group_check_in(&self, gid: i64, today: NaiveDate) -> Result<(usize, Vec<String>)> {
        let mut ok = 0;
        let mut errs = vec![];
        for r in self.group_members(gid)? {
            if r.status.is_open() && r.arrival <= today {
                match self.check_in(r.id, today) {
                    Ok(()) => ok += 1,
                    Err(e) => errs.push(format!("Res. {}: {e}", r.id)),
                }
            }
        }
        Ok((ok, errs))
    }
    /// Gruppenstorno: alle offenen Mitglieder.
    pub fn group_cancel(&self, gid: i64) -> Result<(usize, Vec<String>)> {
        let mut ok = 0;
        let mut errs = vec![];
        for r in self.group_members(gid)? {
            if r.status.is_open() {
                match self.cancel_reservation(r.id) {
                    Ok(()) => ok += 1,
                    Err(e) => errs.push(format!("Res. {}: {e}", r.id)),
                }
            }
        }
        self.conn.execute("UPDATE groups SET status='cancelled' WHERE id=? AND ?=0", params![gid, errs.len() as i64])?;
        Ok((ok, errs))
    }

    /// Gruppenrechnung: alle offenen Positionen (Fenster `window`) aller Mitglieder auf eine Rechnung mit Gruppennamen.
    pub fn close_group_invoice(&mut self, gid: i64, window: i64, today: NaiveDate) -> Result<Invoice> {
        let g = self.group(gid)?.ok_or_else(|| Error::Invalid("Gruppe nicht gefunden".into()))?;
        let mut ids = vec![];
        for r in self.group_members(gid)? {
            if r.status == Status::CheckedIn {
                self.post_lodging(r.id, today)?;
            }
            if matches!(r.status, Status::CheckedIn | Status::CheckedOut) {
                ids.extend(self.postings(r.id)?.into_iter().filter(|p| p.invoice_id.is_none() && p.kind != "payment" && p.window == window).map(|p| p.id));
            }
        }
        if ids.is_empty() {
            return invalid("Keine offenen Positionen bei eingecheckten Gruppenmitgliedern");
        }
        let recipient = match g.contact_guest_id.and_then(|c| self.guest(c).ok().flatten()) {
            Some(c) => format!("{}\nGruppe {}", crate::billing::address_block(&c), g.name),
            None => format!("Gruppe {}", g.name),
        };
        let inv = self.create_invoice(None, Some(gid), window, &ids, &recipient, &g.invoice_text, false, today)?;
        // Gruppenzahlungen laufen über die Kontakt-Reservierung (erste Reservierung der Gruppe)
        Ok(inv)
    }
    pub fn group_invoices(&self, gid: i64) -> Result<Vec<Invoice>> {
        let mut s = self.conn.prepare(&format!("SELECT {INV_COLS} FROM invoices WHERE group_id=? ORDER BY id"))?;
        let v = s.query_map([gid], map_invoice)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
}

fn map_group(r: &rusqlite::Row) -> rusqlite::Result<Group> {
    Ok(Group {
        id: r.get(0)?,
        name: r.get(1)?,
        status: r.get(2)?,
        remark: r.get(3)?,
        invoice_text: r.get(4)?,
        res_code: r.get(5)?,
        contact_guest_id: r.get(6)?,
    })
}
