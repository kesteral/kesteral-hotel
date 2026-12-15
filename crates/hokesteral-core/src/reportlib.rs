//! Listen und Statistiken. Jeder Bericht liefert eine Tabelle (Spalten, Zeilen, Summenzeile),
//! die die Oberfläche anzeigt, als CSV exportiert oder als PDF druckt.

use crate::db::*;
use crate::model::*;
use chrono::{Datelike, Duration, NaiveDate, Weekday};
use std::collections::BTreeMap;

#[derive(Debug, Clone, Default)]
pub struct Table {
    pub title: String,
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub sums: Vec<String>,
}
impl Table {
    fn new(title: &str, cols: &[&str]) -> Table {
        Table { title: title.into(), columns: cols.iter().map(|c| c.to_string()).collect(), ..Default::default() }
    }
    fn row(&mut self, v: Vec<String>) {
        self.rows.push(v);
    }
    pub fn to_csv(&self) -> String {
        let esc = |s: &str| if s.contains([';', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() };
        let line = |v: &[String]| v.iter().map(|s| esc(s)).collect::<Vec<_>>().join(";");
        let mut out = format!("\u{feff}{}\n", line(&self.columns));
        for r in &self.rows {
            out += &line(r);
            out.push('\n');
        }
        if !self.sums.is_empty() {
            out += &line(&self.sums);
            out.push('\n');
        }
        out
    }
}

/// (ID, Rubrik, Titel). Reihenfolge = Anzeige.
pub const REPORTS: &[(&str, &str, &str)] = &[
    ("arrivals", "Anreisen", "Anreiseliste"),
    ("arrivals_zip", "Anreisen", "Anreiseliste nach PLZ"),
    ("arrivals_notes", "Anreisen", "Anreisen mit Check-in-Notizen"),
    ("arrivals_groups", "Anreisen", "Gruppenanreisen"),
    ("arrivals_unassigned", "Anreisen", "Reservierungen ohne Zimmer"),
    ("registration_needed", "Anreisen", "Meldescheinpflichtige Anreisen"),
    ("inhouse", "Inhouse", "Gäste im Haus"),
    ("inhouse_balance", "Inhouse", "Gäste im Haus mit Saldo"),
    ("breakfast", "Inhouse", "Frühstücksliste"),
    ("citytax", "Inhouse", "Kurtaxe-/Abgabenliste"),
    ("messages_open", "Inhouse", "Offene Nachrichten"),
    ("departures", "Abreisen", "Abreiseliste"),
    ("departures_open", "Abreisen", "Abreisen mit offenem Saldo"),
    ("departures_notes", "Abreisen", "Abreisen mit Check-out-Notizen"),
    ("res_new", "Reservierungen", "Neue Reservierungen (Buchungseingang)"),
    ("res_cancelled", "Reservierungen", "Stornierungen"),
    ("res_noshow", "Reservierungen", "No-Shows"),
    ("res_options", "Reservierungen", "Optionen und Tentativ-Buchungen"),
    ("res_pricecode", "Reservierungen", "Reservierungen nach Preiscode"),
    ("res_rescode", "Reservierungen", "Reservierungen nach Reservierungscode"),
    ("res_allotments", "Reservierungen", "Kontingentauslastung"),
    ("occ_daily", "Belegung", "Belegung je Tag"),
    ("occ_category", "Belegung", "Belegung je Kategorie"),
    ("room_history", "Belegung", "Zimmerhistorie"),
    ("forecast_day", "Forecast", "Forecast je Tag"),
    ("forecast_month", "Forecast", "Forecast je Monat"),
    ("hk_list", "Hausdame", "Reinigungsliste"),
    ("rev_daily", "Umsatz", "Umsatz je Tag"),
    ("rev_vat", "Umsatz", "Umsatz je Steuersatz"),
    ("rev_department", "Umsatz", "Umsatz je Abteilung"),
    ("rev_article", "Umsatz", "Umsatz je Artikel"),
    ("payments", "Umsatz", "Zahlungen je Finanzweg"),
    ("invoice_journal", "Umsatz", "Rechnungsausgangsbuch"),
    ("open_folios", "Umsatz", "Offene Folios"),
    ("deposits", "Umsatz", "Anzahlungen / Depots"),
    ("debitors", "Kasse", "Offene Debitoren"),
    ("vouchers", "Kasse", "Gutscheine"),
    ("cashbook", "Kasse", "Kassenbuch"),
    ("stock", "Lager", "Inventurliste"),
    ("stock_low", "Lager", "Artikel unter Mindestbestand"),
    ("market", "Marketing", "Marktsegment-Statistik"),
    ("origin", "Marketing", "Herkunftsstatistik und Provision"),
    ("companies", "Marketing", "Umsatz je Firma"),
    ("top_guests", "Marketing", "Top-Gäste nach Umsatz"),
    ("nationality", "Marketing", "Gäste nach Herkunftsland (Beherbergungsstatistik)"),
    ("birthdays", "Marketing", "Geburtstagsliste"),
    ("manager", "Manager", "Managerbericht"),
    ("weekpart", "Manager", "Wochentage: Business (Mo–Do) und Wochenende (Fr–So)"),
    ("year_compare", "Manager", "Jahresvergleich je Monat"),
    ("cancel_rate", "Manager", "Stornoquote"),
    ("hpvp", "Manager", "Bericht Halb-/Vollpension und Pakete"),
    ("events", "Tagung", "Veranstaltungen"),
];

fn pct(a: i64, b: i64) -> String {
    if b == 0 { "–".into() } else { format!("{:.1} %", a as f64 * 100.0 / b as f64) }
}
fn days(from: NaiveDate, to: NaiveDate) -> impl Iterator<Item = NaiveDate> {
    let n = (to - from).num_days().max(0);
    (0..=n).map(move |i| from + Duration::days(i))
}

/// Kennzahlen für einen Zeitraum [from, to].
#[derive(Debug, Clone, Default)]
pub struct Period {
    pub room_nights_available: i64,
    pub room_nights_sold: i64,
    pub persons: i64,
    pub lodging_net: i64,
    pub revenue_gross: i64,
    pub arrivals: i64,
    pub cancellations: i64,
}
impl Period {
    pub fn occupancy(&self) -> f64 {
        if self.room_nights_available == 0 { 0.0 } else { self.room_nights_sold as f64 * 100.0 / self.room_nights_available as f64 }
    }
    pub fn adr(&self) -> i64 {
        if self.room_nights_sold == 0 { 0 } else { self.lodging_net / self.room_nights_sold }
    }
    pub fn revpar(&self) -> i64 {
        if self.room_nights_available == 0 { 0 } else { self.lodging_net / self.room_nights_available }
    }
}

impl Db {
    fn guest_name(&self, id: i64) -> String {
        self.guest(id).ok().flatten().map(|g| if g.company.is_empty() { g.display() } else { format!("{} ({})", g.display(), g.company) }).unwrap_or_default()
    }
    fn room_no(&self, rooms: &[Room], id: Option<i64>) -> String {
        id.and_then(|i| rooms.iter().find(|r| r.id == i)).map(|r| r.number.clone()).unwrap_or_else(|| "–".into())
    }
    fn cat_name(cats: &[Category], id: i64) -> String {
        cats.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default()
    }
    fn res_where(&self, cond: &str, args: &[String]) -> Result<Vec<Reservation>> {
        let mut s = self.conn.prepare(&format!("SELECT {RES_COLS} FROM reservations WHERE {cond}"))?;
        let v = s.query_map(rusqlite::params_from_iter(args.iter()), map_res)?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }

    /// Kennzahlen eines Zeitraums (inkl. beider Grenzen).
    pub fn period_stats(&self, from: NaiveDate, to: NaiveDate) -> Result<Period> {
        let mut p = Period::default();
        for s in self.daily_stats(from, to + Duration::days(1))? {
            p.room_nights_available += s.available;
            p.room_nights_sold += s.occupied;
            p.persons += s.persons;
            p.lodging_net += s.lodging_net_cents;
        }
        p.revenue_gross = self.revenue_by_vat(from, to)?.iter().map(|l| l.gross).sum();
        p.arrivals = self.res_where("arrival>=?1 AND arrival<=?2 AND status IN ('checked_in','checked_out')", &[from.to_string(), to.to_string()])?.len() as i64;
        p.cancellations = self.conn.query_row(
            "SELECT COUNT(*) FROM audit WHERE action='Reservierung' AND detail LIKE '%→ Storniert' AND substr(ts,1,10)>=?1 AND substr(ts,1,10)<=?2",
            [from.to_string(), to.to_string()],
            |r| r.get(0),
        )?;
        Ok(p)
    }

    /// Monatsreihe eines Jahres: (Monat, Auslastung %, Durchschnittspreis netto in Cent).
    pub fn monthly_series(&self, year: i32) -> Result<Vec<(u32, f64, i64)>> {
        let mut v = vec![];
        for m in 1..=12 {
            let from = NaiveDate::from_ymd_opt(year, m, 1).unwrap_or_default();
            let to = if m == 12 { NaiveDate::from_ymd_opt(year + 1, 1, 1) } else { NaiveDate::from_ymd_opt(year, m + 1, 1) }.unwrap_or_default() - Duration::days(1);
            let p = self.period_stats(from, to)?;
            v.push((m, p.occupancy(), p.adr()));
        }
        Ok(v)
    }

    pub fn run_report(&self, id: &str, from: NaiveDate, to: NaiveDate) -> Result<Table> {
        let rooms = self.rooms()?;
        let cats = self.categories()?;
        let title = REPORTS.iter().find(|r| r.0 == id).map(|r| r.2).unwrap_or("Bericht");
        let range = format!("{title} ({} – {})", date_de(from), date_de(to));
        let ds = |d: NaiveDate| d.to_string();
        let res_row = |r: &Reservation| -> Vec<String> {
            vec![
                r.id.to_string(),
                self.guest_name(r.guest_id),
                self.room_no(&rooms, r.room_id),
                Self::cat_name(&cats, r.category_id),
                date_de(r.arrival),
                date_de(r.departure),
                r.adults.to_string(),
                r.status.label().to_string(),
            ]
        };
        const RES_COLS_T: [&str; 8] = ["Nr.", "Gast", "Zimmer", "Kategorie", "Anreise", "Abreise", "Pers.", "Status"];
        let mut t;
        match id {
            "arrivals" | "arrivals_zip" | "arrivals_notes" | "arrivals_groups" | "registration_needed" => {
                let mut list = self.res_where(
                    "arrival>=?1 AND arrival<=?2 AND status IN ('option','tentative','definite','checked_in','checked_out') ORDER BY arrival",
                    &[ds(from), ds(to)],
                )?;
                t = Table::new(&range, &RES_COLS_T);
                match id {
                    "arrivals_zip" => {
                        t.columns.push("PLZ/Ort".into());
                        let mut keyed: Vec<(String, Reservation)> = list
                            .into_iter()
                            .map(|r| (self.guest(r.guest_id).ok().flatten().map(|g| format!("{} {}", g.zip, g.city)).unwrap_or_default(), r))
                            .collect();
                        keyed.sort_by(|a, b| a.0.cmp(&b.0));
                        for (z, r) in keyed {
                            let mut row = res_row(&r);
                            row.push(z);
                            t.row(row);
                        }
                    }
                    "arrivals_notes" => {
                        t.columns.push("Check-in-Notiz".into());
                        list.retain(|r| !r.checkin_note.trim().is_empty() || !r.note.trim().is_empty());
                        for r in &list {
                            let mut row = res_row(r);
                            row.push(format!("{} {}", r.checkin_note, r.note).trim().to_string());
                            t.row(row);
                        }
                    }
                    "arrivals_groups" => {
                        t.columns.push("Gruppe".into());
                        for r in list.iter().filter(|r| r.group_id.is_some()) {
                            let mut row = res_row(r);
                            row.push(self.group(r.group_id.unwrap_or(0))?.map(|g| g.name).unwrap_or_default());
                            t.row(row);
                        }
                    }
                    "registration_needed" => {
                        t.columns.push("Staatsangehörigkeit".into());
                        for r in &list {
                            if let Some(g) = self.guest(r.guest_id)? {
                                if g.needs_registration_form() {
                                    let mut row = res_row(r);
                                    row.push(g.nationality.clone());
                                    t.row(row);
                                }
                            }
                        }
                    }
                    _ => {
                        for r in &list {
                            t.row(res_row(r));
                        }
                    }
                }
                t.sums = vec![format!("{} Reservierungen", t.rows.len())];
            }
            "arrivals_unassigned" => {
                t = Table::new(&range, &RES_COLS_T);
                for r in self.res_where(
                    "room_id IS NULL AND arrival<=?2 AND departure>?1 AND status IN ('option','tentative','definite') ORDER BY arrival",
                    &[ds(from), ds(to)],
                )? {
                    t.row(res_row(&r));
                }
            }
            "inhouse" | "inhouse_balance" => {
                t = Table::new(title, &RES_COLS_T);
                if id == "inhouse_balance" {
                    t.columns.push("Saldo".into());
                }
                let mut sum = 0;
                for r in self.inhouse()? {
                    let mut row = res_row(&r);
                    if id == "inhouse_balance" {
                        let open = totals(&self.postings(r.id)?).open;
                        sum += open;
                        row.push(euro(open));
                    }
                    t.row(row);
                }
                t.sums = vec![format!("{} Zimmer", t.rows.len())];
                if id == "inhouse_balance" {
                    t.sums.resize(8, String::new());
                    t.sums.push(euro(sum));
                }
            }
            "breakfast" | "hpvp" => {
                t = Table::new(&range, &["Datum", "Zimmer", "Gast", "Personen", "Leistung"]);
                let mut total = 0;
                for day in days(from, to) {
                    for r in self.res_where(
                        "arrival<?1 AND departure>=?1 AND status IN ('definite','checked_in','checked_out')",
                        &[ds(day)],
                    )? {
                        let mut items: Vec<String> = vec![];
                        if r.breakfast {
                            items.push("Frühstück".into());
                        }
                        if id == "hpvp" {
                            items.extend(self.res_extras(r.id)?.into_iter().map(|x| x.text));
                        }
                        if !items.is_empty() {
                            total += r.adults;
                            t.row(vec![date_de(day), self.room_no(&rooms, r.room_id), self.guest_name(r.guest_id), r.adults.to_string(), items.join(", ")]);
                        }
                    }
                }
                t.sums = vec!["Summe".into(), String::new(), String::new(), total.to_string(), String::new()];
            }
            "citytax" => {
                t = Table::new(&range, &["Datum", "Res.", "Gast", "Art", "Personen", "Betrag"]);
                let mut sum = 0;
                let mut s = self.conn.prepare(
                    "SELECT date,reservation_id,text,qty,qty*unit_cents FROM postings WHERE kind IN ('citytax','lodgingtax') AND date>=? AND date<=? ORDER BY date",
                )?;
                let rows: Vec<(String, Option<i64>, String, i64, i64)> =
                    s.query_map([ds(from), ds(to)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))?.collect::<std::result::Result<_, _>>()?;
                for (d0, rid, text, qty, amt) in rows {
                    let g = rid.and_then(|x| self.reservation(x).ok().flatten()).map(|r| self.guest_name(r.guest_id)).unwrap_or_default();
                    sum += amt;
                    t.row(vec![date_de(d(d0)), rid.map(|x| x.to_string()).unwrap_or_default(), g, text, qty.to_string(), euro(amt)]);
                }
                t.sums = vec!["Summe".into(), String::new(), String::new(), String::new(), String::new(), euro(sum)];
            }
            "messages_open" => {
                t = Table::new(title, &["Zeit", "Res.", "Nachricht"]);
                for m in self.messages(None, true)? {
                    t.row(vec![m.created, m.reservation_id.map(|x| x.to_string()).unwrap_or_default(), m.text]);
                }
            }
            "departures" | "departures_open" | "departures_notes" => {
                t = Table::new(&range, &RES_COLS_T);
                if id != "departures" {
                    t.columns.push(if id == "departures_open" { "Saldo" } else { "Check-out-Notiz" }.into());
                }
                for r in self.res_where("departure>=?1 AND departure<=?2 AND status IN ('checked_in','checked_out','definite') ORDER BY departure", &[ds(from), ds(to)])? {
                    let mut row = res_row(&r);
                    match id {
                        "departures_open" => {
                            let open = totals(&self.postings(r.id)?).open;
                            if open == 0 {
                                continue;
                            }
                            row.push(euro(open));
                        }
                        "departures_notes" => {
                            if r.checkout_note.trim().is_empty() {
                                continue;
                            }
                            row.push(r.checkout_note.clone());
                        }
                        _ => {}
                    }
                    t.row(row);
                }
                t.sums = vec![format!("{} Reservierungen", t.rows.len())];
            }
            "res_new" | "res_cancelled" => {
                t = Table::new(&range, &["Zeit", "Benutzer", "Res.", "Gast", "Anreise", "Abreise", "Status"]);
                let pat = if id == "res_new" { "% angelegt%" } else { "%→ Storniert" };
                let mut s = self.conn.prepare(
                    "SELECT ts,user,res FROM audit WHERE action='Reservierung' AND detail LIKE ?1 AND res IS NOT NULL AND substr(ts,1,10)>=?2 AND substr(ts,1,10)<=?3 ORDER BY id",
                )?;
                let rows: Vec<(String, String, i64)> =
                    s.query_map([pat.to_string(), ds(from), ds(to)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
                for (ts, user, rid) in rows {
                    if let Some(r) = self.reservation(rid)? {
                        t.row(vec![ts, user, rid.to_string(), self.guest_name(r.guest_id), date_de(r.arrival), date_de(r.departure), r.status.label().into()]);
                    }
                }
                t.sums = vec![format!("{} Vorgänge", t.rows.len())];
            }
            "res_noshow" | "res_options" => {
                t = Table::new(&range, &RES_COLS_T);
                t.columns.push("Option bis".into());
                let st = if id == "res_noshow" { "'no_show'" } else { "'option','tentative'" };
                for r in self.res_where(&format!("status IN ({st}) AND arrival>=?1 AND arrival<=?2 ORDER BY arrival"), &[ds(from), ds(to)])? {
                    let mut row = res_row(&r);
                    row.push(r.option_until.map(date_de).unwrap_or_default());
                    t.row(row);
                }
            }
            "res_pricecode" | "res_rescode" => {
                let col = if id == "res_pricecode" { "Preiscode" } else { "Reservierungscode" };
                t = Table::new(&range, &[col, "Reservierungen", "Nächte", "Logis brutto"]);
                let mut map: BTreeMap<String, (i64, i64, i64)> = BTreeMap::new();
                for r in self.res_where("arrival<=?2 AND departure>?1 AND status NOT IN ('cancelled','no_show')", &[ds(from), ds(to)])? {
                    let key = if id == "res_pricecode" { r.price_code.clone() } else { r.res_code.clone() };
                    let e = map.entry(if key.is_empty() { "(ohne)".into() } else { key }).or_default();
                    let n = (r.departure - r.arrival).num_days();
                    e.0 += 1;
                    e.1 += n;
                    e.2 += r.rate_cents * n;
                }
                for (k, (a, b, c)) in map {
                    t.row(vec![k, a.to_string(), b.to_string(), euro(c)]);
                }
            }
            "res_allotments" => {
                t = Table::new(&range, &["Kontingent", "Kategorie", "Datum", "Zimmer", "Abgerufen", "Frei", "Freigabe"]);
                for a in self.allotments()? {
                    for day in days(from.max(a.from), to.min(a.to - Duration::days(1))) {
                        let used = self.allotment_used(a.id, day, None)?;
                        t.row(vec![
                            a.name.clone(),
                            Self::cat_name(&cats, a.category_id),
                            date_de(day),
                            a.rooms.to_string(),
                            used.to_string(),
                            (a.rooms - used).to_string(),
                            a.release.map(date_de).unwrap_or_default(),
                        ]);
                    }
                }
            }
            "occ_daily" | "forecast_day" => {
                t = Table::new(&range, &["Datum", "Tag", "Belegt", "Verfügbar", "Auslastung", "Personen", "Anreisen", "Abreisen", "Logis netto", "Optionen"]);
                let wd = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
                let (mut so, mut sa, mut sp, mut sn) = (0, 0, 0, 0);
                for s in self.daily_stats(from, to + Duration::days(1))? {
                    let arr = self.arrivals_on(s.date)?.len();
                    let dep = self.res_where("departure=?1 AND status IN ('definite','checked_in','checked_out')", &[ds(s.date)])?.len();
                    let opt: i64 = self.conn.query_row(
                        "SELECT COUNT(*) FROM reservations WHERE status IN ('option','tentative') AND arrival<=?1 AND departure>?1",
                        [ds(s.date)],
                        |r| r.get(0),
                    )?;
                    so += s.occupied;
                    sa += s.available;
                    sp += s.persons;
                    sn += s.lodging_net_cents;
                    t.row(vec![
                        date_de(s.date),
                        wd[s.date.weekday().num_days_from_monday() as usize].into(),
                        s.occupied.to_string(),
                        s.available.to_string(),
                        pct(s.occupied, s.available),
                        s.persons.to_string(),
                        arr.to_string(),
                        dep.to_string(),
                        euro(s.lodging_net_cents),
                        opt.to_string(),
                    ]);
                }
                t.sums = vec!["Summe".into(), String::new(), so.to_string(), sa.to_string(), pct(so, sa), sp.to_string(), String::new(), String::new(), euro(sn), String::new()];
            }
            "forecast_month" => {
                t = Table::new(&range, &["Monat", "Zimmernächte", "Verfügbar", "Auslastung", "Personen", "Logis netto", "ADR", "RevPAR"]);
                let mut m = NaiveDate::from_ymd_opt(from.year(), from.month(), 1).unwrap_or(from);
                while m <= to {
                    let next = if m.month() == 12 { NaiveDate::from_ymd_opt(m.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(m.year(), m.month() + 1, 1) }.unwrap_or(to);
                    let p = self.period_stats(m, next - Duration::days(1))?;
                    t.row(vec![
                        m.format("%m/%Y").to_string(),
                        p.room_nights_sold.to_string(),
                        p.room_nights_available.to_string(),
                        format!("{:.1} %", p.occupancy()),
                        p.persons.to_string(),
                        euro(p.lodging_net),
                        euro(p.adr()),
                        euro(p.revpar()),
                    ]);
                    m = next;
                }
            }
            "occ_category" => {
                t = Table::new(&range, &["Kategorie", "Zimmer", "Zimmernächte", "Verfügbar", "Auslastung", "Logis brutto"]);
                let n = (to - from).num_days() + 1;
                for c in &cats {
                    let count = rooms.iter().filter(|r| r.category_id == c.id && r.hk != Housekeeping::OutOfOrder).count() as i64;
                    let mut sold = 0;
                    let mut rev = 0;
                    for r in self.res_where(
                        "category_id=?3 AND arrival<=?2 AND departure>?1 AND status IN ('definite','checked_in','checked_out')",
                        &[ds(from), ds(to), c.id.to_string()],
                    )? {
                        let a = r.arrival.max(from);
                        let b = r.departure.min(to + Duration::days(1));
                        let k = (b - a).num_days().max(0);
                        sold += k;
                        rev += k * r.rate_cents;
                    }
                    t.row(vec![c.name.clone(), count.to_string(), sold.to_string(), (count * n).to_string(), pct(sold, count * n), euro(rev)]);
                }
            }
            "room_history" => {
                t = Table::new(&range, &["Zimmer", "Res.", "Gast", "Anreise", "Abreise", "Status"]);
                for room in &rooms {
                    for r in self.res_where(
                        "room_id=?3 AND arrival<=?2 AND departure>?1 AND status NOT IN ('cancelled') ORDER BY arrival",
                        &[ds(from), ds(to), room.id.to_string()],
                    )? {
                        t.row(vec![room.number.clone(), r.id.to_string(), self.guest_name(r.guest_id), date_de(r.arrival), date_de(r.departure), r.status.label().into()]);
                    }
                }
            }
            "hk_list" => {
                t = Table::new(&format!("Reinigungsliste {}", date_de(from)), &["Zimmer", "Etage", "Status", "Belegung", "Gast", "Abreise"]);
                for room in &rooms {
                    let occ = self.res_where(
                        "room_id=?2 AND arrival<=?1 AND departure>=?1 AND status IN ('definite','checked_in','option','tentative')",
                        &[ds(from), room.id.to_string()],
                    )?;
                    let (state, guest, dep) = match occ.iter().find(|r| r.status == Status::CheckedIn) {
                        Some(r) if r.departure == from => ("Abreise".to_string(), self.guest_name(r.guest_id), date_de(r.departure)),
                        Some(r) => ("Bleibe".to_string(), self.guest_name(r.guest_id), date_de(r.departure)),
                        None => match occ.iter().find(|r| r.arrival == from) {
                            Some(r) => ("Anreise".to_string(), self.guest_name(r.guest_id), date_de(r.departure)),
                            None => ("frei".to_string(), String::new(), String::new()),
                        },
                    };
                    t.row(vec![room.number.clone(), room.floor.to_string(), room.hk.label().into(), state, guest, dep]);
                }
            }
            "rev_daily" => {
                t = Table::new(&range, &["Datum", "Logis", "Frühstück", "Kurtaxe/Abgaben", "Sonstiges", "Gesamt brutto", "Zahlungen"]);
                let mut tot = [0i64; 6];
                for day in days(from, to) {
                    let get = |cond: &str| -> Result<i64> {
                        Ok(self.conn.query_row(&format!("SELECT COALESCE(SUM(qty*unit_cents),0) FROM postings WHERE date=?1 AND {cond}"), [ds(day)], |r| r.get(0))?)
                    };
                    let v = [
                        get("kind='lodging'")?,
                        get("kind='breakfast'")?,
                        get("kind IN ('citytax','lodgingtax')")?,
                        get("kind NOT IN ('lodging','breakfast','citytax','lodgingtax','payment')")?,
                        get("kind<>'payment'")?,
                        -get("kind='payment'")?,
                    ];
                    for i in 0..6 {
                        tot[i] += v[i];
                    }
                    let mut row = vec![date_de(day)];
                    row.extend(v.iter().map(|x| euro(*x)));
                    t.row(row);
                }
                t.sums = std::iter::once("Summe".to_string()).chain(tot.iter().map(|x| euro(*x))).collect();
            }
            "rev_vat" => {
                t = Table::new(&range, &["Steuersatz", "Brutto", "Netto", "Steuer"]);
                let (mut g, mut n, mut v) = (0, 0, 0);
                for l in self.revenue_by_vat(from, to)? {
                    g += l.gross;
                    n += l.net;
                    v += l.vat;
                    t.row(vec![format!("{} %", l.rate), euro(l.gross), euro(l.net), euro(l.vat)]);
                }
                t.sums = vec!["Summe".into(), euro(g), euro(n), euro(v)];
            }
            "rev_department" | "rev_article" => {
                let (col, key) = if id == "rev_department" {
                    ("Abteilung", "CASE WHEN department='' THEN kind ELSE department END")
                } else {
                    ("Artikel", "text")
                };
                t = Table::new(&range, &[col, "Menge", "Brutto"]);
                let extra = if id == "rev_article" { "AND article_id IS NOT NULL" } else { "" };
                let mut s = self.conn.prepare(&format!(
                    "SELECT {key}, SUM(qty), SUM(qty*unit_cents) FROM postings WHERE kind<>'payment' AND date>=? AND date<=? {extra} GROUP BY 1 ORDER BY 3 DESC"
                ))?;
                let rows: Vec<(String, i64, i64)> = s.query_map([ds(from), ds(to)], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect::<std::result::Result<_, _>>()?;
                let sum: i64 = rows.iter().map(|r| r.2).sum();
                for (k, q, v) in rows {
                    t.row(vec![k, q.to_string(), euro(v)]);
                }
                t.sums = vec!["Summe".into(), String::new(), euro(sum)];
            }
            "payments" => {
                t = Table::new(&range, &["Finanzweg", "Betrag"]);
                let mut s = self.conn.prepare(
                    "SELECT text, SUM(-qty*unit_cents) FROM postings WHERE kind='payment' AND date>=? AND date<=? GROUP BY text ORDER BY text",
                )?;
                let rows: Vec<(String, i64)> = s.query_map([ds(from), ds(to)], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<std::result::Result<_, _>>()?;
                let sum: i64 = rows.iter().map(|r| r.1).sum();
                for (k, v) in rows {
                    t.row(vec![k, euro(v)]);
                }
                t.sums = vec!["Summe".into(), euro(sum)];
            }
            "invoice_journal" => {
                t = Table::new(&range, &["Nummer", "Datum", "Art", "Empfänger", "Fenster", "Brutto", "Storniert"]);
                let mut sum = 0;
                for inv in self.invoice_archive("", from, to)?.into_iter().rev() {
                    sum += inv.total_cents;
                    t.row(vec![
                        inv.number.clone(),
                        date_de(inv.created),
                        if inv.kind == InvoiceKind::Credit { "Gutschrift".into() } else if inv.express { "Express".into() } else { "Rechnung".into() },
                        inv.recipient.lines().next().unwrap_or("").to_string(),
                        inv.window.to_string(),
                        euro(inv.total_cents),
                        if self.is_cancelled_invoice(inv.id)? { "ja".into() } else { String::new() },
                    ]);
                }
                t.sums = vec!["Summe".into(), String::new(), String::new(), String::new(), String::new(), euro(sum), String::new()];
            }
            "open_folios" => {
                t = Table::new(title, &["Res.", "Gast", "Status", "Nicht abgerechnet", "Saldo"]);
                for r in self.res_where("status IN ('checked_in','checked_out','option','tentative','definite') ORDER BY id", &[])? {
                    let ps = self.postings(r.id)?;
                    let unbilled: i64 = ps.iter().filter(|p| p.invoice_id.is_none() && p.kind != "payment").map(|p| p.total_cents()).sum();
                    let open = totals(&ps).open;
                    if unbilled != 0 || open != 0 {
                        t.row(vec![r.id.to_string(), self.guest_name(r.guest_id), r.status.label().into(), euro(unbilled), euro(open)]);
                    }
                }
            }
            "deposits" => {
                t = Table::new(title, &["Res.", "Gast", "Anreise", "Anzahlung"]);
                let mut sum = 0;
                for r in self.res_where("status IN ('option','tentative','definite') ORDER BY arrival", &[])? {
                    let paid = totals(&self.postings(r.id)?).payments;
                    if paid != 0 {
                        sum += paid;
                        t.row(vec![r.id.to_string(), self.guest_name(r.guest_id), date_de(r.arrival), euro(paid)]);
                    }
                }
                t.sums = vec!["Summe".into(), String::new(), String::new(), euro(sum)];
            }
            "debitors" => {
                t = Table::new(title, &["Rechnung", "Empfänger", "Fällig", "Offen", "Mahnstufe"]);
                let mut sum = 0;
                for x in self.debitors(true)? {
                    let inv = self.invoice(x.invoice_id)?.unwrap_or_default();
                    sum += x.open_cents;
                    t.row(vec![inv.number, inv.recipient.lines().next().unwrap_or("").into(), date_de(x.due), euro(x.open_cents), x.reminders.to_string()]);
                }
                t.sums = vec!["Summe".into(), String::new(), String::new(), euro(sum), String::new()];
            }
            "vouchers" => {
                t = Table::new(title, &["Code", "Ausgestellt", "Gültig bis", "Wert", "Restwert", "Status"]);
                let mut sum = 0;
                for v in self.vouchers()? {
                    if v.status == "open" {
                        sum += v.balance_cents;
                    }
                    t.row(vec![v.code, date_de(v.issued), v.expires.map(date_de).unwrap_or_default(), euro(v.value_cents), euro(v.balance_cents), v.status]);
                }
                t.sums = vec!["Offener Restwert".into(), String::new(), String::new(), String::new(), euro(sum), String::new()];
            }
            "cashbook" => {
                t = Table::new(&range, &["Datum", "Art", "Text", "Betrag", "Benutzer"]);
                for day in days(from, to) {
                    for e in self.cash_entries(day)? {
                        if e.cents != 0 || e.kind == "close" {
                            t.row(vec![date_de(e.date), e.kind, e.text, euro(e.cents), e.user]);
                        }
                    }
                }
                t.sums = vec!["Endbestand".into(), String::new(), String::new(), euro(self.cash_balance(to)?), String::new()];
            }
            "stock" | "stock_low" => {
                t = Table::new(title, &["Nr.", "Artikel", "Abteilung", "Bestand", "Mindestmenge", "Preis"]);
                let list = if id == "stock" { self.articles()?.into_iter().filter(|a| a.track_stock).collect() } else { self.low_stock()? };
                for a in list {
                    t.row(vec![a.number, a.name, a.department, a.stock.to_string(), a.min_stock.to_string(), euro(a.price_cents)]);
                }
            }
            "market" | "origin" => {
                let is_m = id == "market";
                t = Table::new(&range, &[if is_m { "Marktsegment" } else { "Herkunft" }, "Reservierungen", "Nächte", "Personen", "Logis brutto", "Anteil", "Provision"]);
                let comm: BTreeMap<String, f64> = self.origin_codes()?.into_iter().map(|o| (o.code, o.commission_pct)).collect();
                let mut map: BTreeMap<String, (i64, i64, i64, i64)> = BTreeMap::new();
                for r in self.res_where("arrival<=?2 AND departure>?1 AND status IN ('definite','checked_in','checked_out')", &[ds(from), ds(to)])? {
                    let k = if is_m { r.market_code.clone() } else { r.origin_code.clone() };
                    let a = r.arrival.max(from);
                    let b = r.departure.min(to + Duration::days(1));
                    let n = (b - a).num_days().max(0);
                    let e = map.entry(if k.is_empty() { "(ohne)".into() } else { k }).or_default();
                    e.0 += 1;
                    e.1 += n;
                    e.2 += n * r.adults;
                    let mut rev = 0;
                    let mut dd = a;
                    while dd < b {
                        rev += self.rate_for(&r, dd)?;
                        dd += Duration::days(1);
                    }
                    e.3 += rev;
                }
                let total: i64 = map.values().map(|v| v.3).sum();
                let mut csum = 0;
                for (k, (a, b, c, rev)) in map {
                    let pc = if is_m { 0.0 } else { comm.get(&k).copied().unwrap_or(0.0) };
                    let provision = (rev as f64 * pc / 100.0).round() as i64;
                    csum += provision;
                    t.row(vec![k, a.to_string(), b.to_string(), c.to_string(), euro(rev), pct(rev, total), if is_m { String::new() } else { format!("{} ({pc} %)", euro(provision)) }]);
                }
                t.sums = vec!["Summe".into(), String::new(), String::new(), String::new(), euro(total), String::new(), if is_m { String::new() } else { euro(csum) }];
            }
            "companies" | "top_guests" => {
                t = Table::new(&range, &[if id == "companies" { "Firma" } else { "Gast" }, "Aufenthalte", "Nächte", "Umsatz brutto"]);
                let key = if id == "companies" {
                    "CASE WHEN b.company<>'' THEN b.company ELSE g.company END"
                } else {
                    "g.last_name||', '||g.first_name"
                };
                let mut s = self.conn.prepare(&format!(
                    "SELECT {key} AS k, COUNT(DISTINCT r.id), SUM(DISTINCT 0), COALESCE(SUM(CASE WHEN p.kind<>'payment' THEN p.qty*p.unit_cents END),0)
                     FROM reservations r JOIN guests g ON g.id=r.guest_id LEFT JOIN guests b ON b.id=r.booker_id
                     LEFT JOIN postings p ON p.reservation_id=r.id AND p.date>=?1 AND p.date<=?2
                     WHERE r.arrival<=?2 AND r.departure>?1 AND r.status IN ('checked_in','checked_out') AND k<>''
                     GROUP BY k ORDER BY 4 DESC LIMIT 100"
                ))?;
                let rows: Vec<(String, i64, i64)> = s.query_map([ds(from), ds(to)], |r| Ok((r.get(0)?, r.get(1)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
                for (k, n, rev) in rows {
                    let nights: f64 = self.conn.query_row(
                        &format!(
                            "SELECT COALESCE(SUM(julianday(r.departure)-julianday(r.arrival)),0) FROM reservations r JOIN guests g ON g.id=r.guest_id
                             LEFT JOIN guests b ON b.id=r.booker_id WHERE {key}=?3 AND r.arrival<=?2 AND r.departure>?1 AND r.status IN ('checked_in','checked_out')"
                        ),
                        [ds(from), ds(to), k.clone()],
                        |r| r.get(0),
                    )?;
                    t.row(vec![k, n.to_string(), (nights as i64).to_string(), euro(rev)]);
                }
            }
            "nationality" => {
                t = Table::new(&range, &["Herkunftsland", "Ankünfte", "Übernachtungen (Personen)"]);
                let mut map: BTreeMap<String, (i64, i64)> = BTreeMap::new();
                for r in self.res_where("arrival<=?2 AND departure>?1 AND status IN ('checked_in','checked_out')", &[ds(from), ds(to)])? {
                    let g = self.guest(r.guest_id)?.unwrap_or_default();
                    let k = if g.country.trim().is_empty() { "DE".to_string() } else { g.country.trim().to_uppercase() };
                    let e = map.entry(k).or_default();
                    if r.arrival >= from && r.arrival <= to {
                        e.0 += r.adults;
                    }
                    let n = (r.departure.min(to + Duration::days(1)) - r.arrival.max(from)).num_days().max(0);
                    e.1 += n * r.adults;
                }
                let (mut a, mut b) = (0, 0);
                for (k, (x, y)) in map {
                    a += x;
                    b += y;
                    t.row(vec![k, x.to_string(), y.to_string()]);
                }
                t.sums = vec!["Summe".into(), a.to_string(), b.to_string()];
            }
            "birthdays" => {
                t = Table::new(&range, &["Datum", "Gast", "Ort", "Im Haus"]);
                let inhouse: Vec<i64> = self.inhouse()?.iter().map(|r| r.guest_id).collect();
                for (g, day) in self.birthdays(from, (to - from).num_days())? {
                    t.row(vec![date_de(day), g.display(), g.city.clone(), if inhouse.contains(&g.id) { "ja".into() } else { String::new() }]);
                }
            }
            "manager" => {
                t = Table::new(&format!("Managerbericht {}", date_de(to)), &["Kennzahl", "Tag", "Monat bis heute", "Jahr bis heute", "Vorjahr (Jahr bis Datum)"]);
                let day = self.period_stats(to, to)?;
                let mtd = self.period_stats(NaiveDate::from_ymd_opt(to.year(), to.month(), 1).unwrap_or(to), to)?;
                let ytd = self.period_stats(NaiveDate::from_ymd_opt(to.year(), 1, 1).unwrap_or(to), to)?;
                let ly_to = to.with_year(to.year() - 1).unwrap_or(to - Duration::days(365));
                let ly = self.period_stats(NaiveDate::from_ymd_opt(to.year() - 1, 1, 1).unwrap_or(ly_to), ly_to)?;
                let all = [&day, &mtd, &ytd, &ly];
                let line = |name: &str, f: &dyn Fn(&Period) -> String| -> Vec<String> { std::iter::once(name.to_string()).chain(all.iter().map(|p| f(p))).collect() };
                t.row(line("Verkaufte Zimmernächte", &|p| p.room_nights_sold.to_string()));
                t.row(line("Verfügbare Zimmernächte", &|p| p.room_nights_available.to_string()));
                t.row(line("Auslastung", &|p| format!("{:.1} %", p.occupancy())));
                t.row(line("Übernachtungen (Personen)", &|p| p.persons.to_string()));
                t.row(line("Logisumsatz netto", &|p| euro(p.lodging_net)));
                t.row(line("Durchschnittspreis (ADR) netto", &|p| euro(p.adr())));
                t.row(line("RevPAR netto", &|p| euro(p.revpar())));
                t.row(line("Gesamtumsatz brutto", &|p| euro(p.revenue_gross)));
                t.row(line("Anreisen", &|p| p.arrivals.to_string()));
                t.row(line("Stornierungen", &|p| p.cancellations.to_string()));
            }
            "weekpart" => {
                t = Table::new(&range, &["Wochenteil", "Tage", "Zimmernächte", "Auslastung", "Logis netto", "ADR"]);
                let mut acc = [(0i64, 0i64, 0i64, 0i64); 2];
                for s in self.daily_stats(from, to + Duration::days(1))? {
                    let i = if matches!(s.date.weekday(), Weekday::Fri | Weekday::Sat | Weekday::Sun) { 1 } else { 0 };
                    acc[i].0 += 1;
                    acc[i].1 += s.occupied;
                    acc[i].2 += s.available;
                    acc[i].3 += s.lodging_net_cents;
                }
                for (i, name) in ["Business (Mo–Do)", "Wochenende (Fr–So)"].iter().enumerate() {
                    let (n, o, a, rev) = acc[i];
                    t.row(vec![name.to_string(), n.to_string(), o.to_string(), pct(o, a), euro(rev), euro(if o == 0 { 0 } else { rev / o })]);
                }
            }
            "year_compare" => {
                let y = to.year();
                t = Table::new(&format!("Jahresvergleich {} / {}", y, y - 1), &["Monat", &format!("Auslastung {y}"), &format!("Auslastung {}", y - 1), &format!("ADR {y}"), &format!("ADR {}", y - 1)]);
                let a = self.monthly_series(y)?;
                let b = self.monthly_series(y - 1)?;
                for i in 0..12 {
                    t.row(vec![format!("{:02}", i + 1), format!("{:.1} %", a[i].1), format!("{:.1} %", b[i].1), euro(a[i].2), euro(b[i].2)]);
                }
            }
            "cancel_rate" => {
                t = Table::new(&range, &["Kennzahl", "Wert"]);
                let arr = self.res_where("arrival>=?1 AND arrival<=?2", &[ds(from), ds(to)])?;
                let canc = arr.iter().filter(|r| r.status == Status::Cancelled).count() as i64;
                let ns = arr.iter().filter(|r| r.status == Status::NoShow).count() as i64;
                let n = arr.len() as i64;
                t.row(vec!["Reservierungen mit Anreise im Zeitraum".into(), n.to_string()]);
                t.row(vec!["davon storniert".into(), format!("{canc} ({})", pct(canc, n))]);
                t.row(vec!["davon No-Show".into(), format!("{ns} ({})", pct(ns, n))]);
            }
            "events" => {
                t = Table::new(&range, &["Datum", "Von", "Bis", "Raum", "Titel", "Personen", "Status"]);
                let mr = self.meeting_rooms()?;
                for e in self.events(from, to + Duration::days(1))? {
                    let room = mr.iter().find(|m| m.id == e.room_id).map(|m| m.name.clone()).unwrap_or_default();
                    t.row(vec![date_de(e.date), e.from_time, e.to_time, room, e.title, e.persons.to_string(), e.status]);
                }
            }
            _ => return invalid(format!("Unbekannter Bericht: {id}")),
        }
        if t.rows.is_empty() {
            t.rows.push(std::iter::once("Keine Einträge".to_string()).chain(std::iter::repeat_n(String::new(), t.columns.len().saturating_sub(1))).collect());
        }
        Ok(t)
    }

    // ------------------------------------------------ Favoriten und Druckstapel

    pub fn report_favorites(&self) -> Result<Vec<String>> {
        Ok(self.setting("report_favorites")?.unwrap_or_default().split(',').filter(|s| !s.is_empty()).map(String::from).collect())
    }
    pub fn toggle_report_favorite(&self, id: &str) -> Result<()> {
        let mut f = self.report_favorites()?;
        if let Some(i) = f.iter().position(|x| x == id) {
            f.remove(i);
        } else {
            f.push(id.into());
        }
        self.set_setting("report_favorites", &f.join(","))
    }
    /// Stapel „vor“ und „nach“ dem Tagesabschluss (Automatikstapel).
    pub fn report_stack(&self, name: &str) -> Result<Vec<String>> {
        let mut s = self.conn.prepare("SELECT report FROM report_stacks WHERE name=? ORDER BY rowid")?;
        let v = s.query_map([name], |r| r.get(0))?.collect::<std::result::Result<_, _>>()?;
        Ok(v)
    }
    pub fn set_report_stack(&self, name: &str, reports: &[String]) -> Result<()> {
        self.conn.execute("DELETE FROM report_stacks WHERE name=?", [name])?;
        for r in reports {
            self.conn.execute("INSERT OR IGNORE INTO report_stacks(name,report) VALUES(?,?)", [name, r])?;
        }
        Ok(())
    }
}
