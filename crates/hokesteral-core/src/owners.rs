//! Eigentümerverwaltung: Zimmer zuordnen, Abrechnung des Logisumsatzes je Zeitraum.

use crate::db::*;
use crate::model::*;
use crate::reportlib::Table;
use chrono::NaiveDate;
use rusqlite::params;

impl Db {
    pub fn save_owner(&self, o: &Owner) -> Result<i64> {
        if o.name.trim().is_empty() {
            return invalid("Name des Eigentümers fehlt");
        }
        if !(0.0..=100.0).contains(&o.share_pct) {
            return invalid("Anteil muss zwischen 0 und 100 % liegen");
        }
        if o.id == 0 {
            self.conn.execute(
                "INSERT INTO owners(name,address,email,iban,share_pct,notes) VALUES (?,?,?,?,?,?)",
                params![o.name.trim(), o.address, o.email, o.iban, o.share_pct, o.notes],
            )?;
            Ok(self.conn.last_insert_rowid())
        } else {
            self.conn.execute(
                "UPDATE owners SET name=?,address=?,email=?,iban=?,share_pct=?,notes=? WHERE id=?",
                params![o.name.trim(), o.address, o.email, o.iban, o.share_pct, o.notes, o.id],
            )?;
            Ok(o.id)
        }
    }
    pub fn owners(&self) -> Result<Vec<Owner>> {
        let mut st = self.conn.prepare("SELECT id,name,address,email,iban,share_pct,notes FROM owners ORDER BY name")?;
        let v = st
            .query_map([], |r| Ok(Owner { id: r.get(0)?, name: r.get(1)?, address: r.get(2)?, email: r.get(3)?, iban: r.get(4)?, share_pct: r.get(5)?, notes: r.get(6)? }))?
            .collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn delete_owner(&self, id: i64) -> Result<()> {
        self.conn.execute("DELETE FROM room_owners WHERE owner_id=?", [id])?;
        self.conn.execute("DELETE FROM owners WHERE id=?", [id])?;
        Ok(())
    }
    /// Zimmer einem Eigentümer zuordnen (`None` = Hotel selbst).
    pub fn set_room_owner(&self, room_id: i64, owner: Option<i64>) -> Result<()> {
        match owner {
            Some(o) => self.conn.execute("INSERT OR REPLACE INTO room_owners(room_id,owner_id) VALUES (?,?)", params![room_id, o])?,
            None => self.conn.execute("DELETE FROM room_owners WHERE room_id=?", [room_id])?,
        };
        Ok(())
    }
    pub fn room_owner(&self, room_id: i64) -> Result<Option<i64>> {
        use rusqlite::OptionalExtension;
        Ok(self.conn.query_row("SELECT owner_id FROM room_owners WHERE room_id=?", [room_id], |r| r.get(0)).optional()?)
    }
    /// Abrechnung: Logis (brutto und netto) je Zimmer des Eigentümers im Zeitraum und sein Anteil am Netto-Logis.
    pub fn owner_statement(&self, owner_id: i64, from: NaiveDate, to: NaiveDate) -> Result<(Table, i64)> {
        let o = self.owners()?.into_iter().find(|o| o.id == owner_id).ok_or_else(|| Error::Invalid("Eigentümer nicht gefunden".into()))?;
        let mut st = self.conn.prepare(
            "SELECT rm.number, COUNT(DISTINCT p.date), COALESCE(SUM(p.qty*p.unit_cents),0), p.vat
             FROM room_owners ro JOIN rooms rm ON rm.id=ro.room_id
             JOIN reservations r ON r.room_id=rm.id
             JOIN postings p ON p.reservation_id=r.id AND p.kind='lodging' AND p.date>=? AND p.date<=?
             WHERE ro.owner_id=? GROUP BY rm.number, p.vat ORDER BY rm.number",
        )?;
        let rows: Vec<(String, i64, i64, i64)> =
            st.query_map(params![from.to_string(), to.to_string(), owner_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        let mut t = Table {
            title: format!("Eigentümerabrechnung {} ({} – {}), Anteil {} %", o.name, date_de(from), date_de(to), o.share_pct),
            columns: vec!["Zimmer".into(), "Nächte".into(), "Logis brutto".into(), "Logis netto".into(), "Anteil Eigentümer".into()],
            ..Default::default()
        };
        let (mut gross, mut net, mut share, mut nights) = (0, 0, 0, 0);
        for (room, n, g, vat) in rows {
            let nt = crate::billing::net_of(g, vat);
            let sh = (nt as f64 * o.share_pct / 100.0).round() as i64;
            gross += g;
            net += nt;
            share += sh;
            nights += n;
            t.rows.push(vec![room, n.to_string(), euro(g), euro(nt), euro(sh)]);
        }
        t.sums = vec!["Summe".into(), nights.to_string(), euro(gross), euro(net), euro(share)];
        Ok((t, share))
    }
}
