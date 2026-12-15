use crate::*;
use chrono::NaiveDate;

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

struct Fx {
    db: Db,
    cat: i64,
    room: i64,
    g: i64,
}

fn setup() -> Fx {
    let db = Db::open_memory().unwrap();
    db.save_hotel(&Hotel { name: "Test".into(), breakfast_cents: 1800, ..Default::default() }).unwrap();
    let cat = db.add_category("DZ", 10000, 2).unwrap();
    let room = db.add_room("101", cat, 1).unwrap();
    let g = db.save_guest(&Guest { last_name: "Test".into(), ..Default::default() }).unwrap();
    Fx { db, cat, room, g }
}

fn new(fx: &Fx, room: Option<i64>, a: &str, b: &str) -> NewReservation {
    NewReservation {
        guest_id: fx.g,
        room_id: room,
        category_id: fx.cat,
        arrival: day(a),
        departure: day(b),
        adults: 2,
        status: Status::Definite,
        rate_cents: 10700,
        breakfast: true,
        note: String::new(),
        companions: String::new(),
        tax_exempt: false,
        ..Default::default()
    }
}

#[test]
fn overlap_is_rejected_but_back_to_back_is_fine() {
    let fx = setup();
    fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-04")).unwrap();
    assert!(fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-03", "2026-07-05")).is_err());
    fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-04", "2026-07-06")).unwrap();
    fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-06-28", "2026-07-01")).unwrap();
}

#[test]
fn category_capacity_counts_unassigned_and_assigned() {
    let fx = setup();
    fx.db.create_reservation(&new(&fx, None, "2026-07-01", "2026-07-03")).unwrap();
    assert!(fx.db.create_reservation(&new(&fx, None, "2026-07-02", "2026-07-04")).is_err());
    // Auch ein zimmergenaues Angebot darf die einzige, schon zimmerlos vergebene Einheit nicht doppelt belegen.
    assert!(fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-02", "2026-07-04")).is_err());
}

#[test]
fn invalid_input_is_rejected() {
    let fx = setup();
    assert!(fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-03", "2026-07-03")).is_err());
    let mut n = new(&fx, Some(fx.room), "2026-07-01", "2026-07-02");
    n.guest_id = 999;
    assert!(fx.db.create_reservation(&n).is_err());
    let mut n = new(&fx, Some(fx.room), "2026-07-01", "2026-07-02");
    n.adults = 0;
    assert!(fx.db.create_reservation(&n).is_err());
    let other = fx.db.add_category("Suite", 20000, 2).unwrap();
    let mut n = new(&fx, Some(fx.room), "2026-07-01", "2026-07-02");
    n.category_id = other;
    assert!(fx.db.create_reservation(&n).is_err(), "Zimmer passt nicht zur Kategorie");
}

#[test]
fn lodging_is_posted_per_night_and_idempotent() {
    let fx = setup();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-04")).unwrap();
    assert_eq!(fx.db.post_lodging(id, day("2026-07-01")).unwrap(), 2, "nur die erste Nacht");
    assert_eq!(fx.db.post_lodging(id, day("2026-07-01")).unwrap(), 0);
    assert_eq!(fx.db.post_lodging(id, day("2026-07-05")).unwrap(), 4, "Nächte 2 und 3");
    let t = totals(&fx.db.postings(id).unwrap());
    // 3 Nächte * 107,00 + 3 * 2 Pers * 18,00 = 321 + 108 = 429 €
    assert_eq!(t.charges, 42900);
    assert_eq!(t.vat_lines.len(), 1);
    let l = &t.vat_lines[0];
    assert_eq!(l.net + l.vat, l.gross);
    assert_eq!(l.vat, 2807); // 42900 * 7 / 107 = 2806,54 → kaufmännisch 2807
}

#[test]
fn city_tax_is_not_subject_to_vat_and_respects_exemption() {
    let fx = setup();
    let mut h = fx.db.hotel().unwrap();
    h.city_tax_cents = 300;
    fx.db.save_hotel(&h).unwrap();
    let a = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-03")).unwrap();
    let mut ex = new(&fx, Some(fx.room), "2026-07-03", "2026-07-05");
    ex.tax_exempt = true;
    let b = fx.db.create_reservation(&ex).unwrap();
    fx.db.post_lodging(a, day("2026-07-10")).unwrap();
    fx.db.post_lodging(b, day("2026-07-10")).unwrap();
    let ta = totals(&fx.db.postings(a).unwrap());
    assert!(ta.vat_lines.iter().any(|l| l.rate == 0 && l.gross == 2 * 2 * 300 && l.vat == 0));
    let tb = totals(&fx.db.postings(b).unwrap());
    assert!(tb.vat_lines.iter().all(|l| l.rate != 0));
}

fn stay_and_invoice(fx: &mut Fx) -> (i64, Invoice) {
    let id = fx.db.create_reservation(&new(fx, Some(fx.room), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let inv = fx.db.close_invoice(id, day("2026-07-02")).unwrap();
    (id, inv)
}

#[test]
fn full_stay_to_invoice_and_checkout() {
    let mut fx = setup();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-02")).unwrap();
    assert!(fx.db.check_in(id, day("2026-06-30")).is_err(), "zu früh");
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    assert!(fx.db.check_out(id, day("2026-07-02")).is_err(), "nicht abgerechnet");
    let inv = fx.db.close_invoice(id, day("2026-07-02")).unwrap();
    assert_eq!(inv.number, "R-2026-000001");
    assert!(fx.db.check_out(id, day("2026-07-02")).is_err(), "Saldo offen");
    fx.db.add_payment(id, day("2026-07-02"), "Karte", inv.total_cents).unwrap();
    fx.db.check_out(id, day("2026-07-02")).unwrap();
    assert_eq!(fx.db.rooms().unwrap()[0].hk, Housekeeping::Dirty);
    assert!(fx.db.close_invoice(id, day("2026-07-02")).is_err(), "nichts mehr offen");
    let txt = fx.db.invoice_text(&inv).unwrap();
    assert!(txt.contains("R-2026-000001") && txt.contains("MwSt  7 %"));
}

#[test]
fn deposit_is_a_payment_before_checkin_and_cancel_requires_refund() {
    let fx = setup();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.add_payment(id, day("2026-06-01"), "Überweisung", 5000).unwrap();
    assert!(fx.db.cancel_reservation(id).is_err());
    fx.db.add_payment(id, day("2026-06-02"), "Überweisung", -5000).unwrap();
    fx.db.cancel_reservation(id).unwrap();
    assert_eq!(fx.db.reservation(id).unwrap().unwrap().status, Status::Cancelled);
}

#[test]
fn invoice_cancellation_creates_credit_note_and_reopens_lines() {
    let mut fx = setup();
    let (id, inv) = stay_and_invoice(&mut fx);
    let before = totals(&fx.db.postings(id).unwrap());
    let credit = fx.db.cancel_invoice(inv.id, day("2026-07-02")).unwrap();
    assert_eq!(credit.number, "G-2026-000001");
    assert_eq!(credit.total_cents, -inv.total_cents);
    assert!(fx.db.cancel_invoice(inv.id, day("2026-07-02")).is_err(), "nicht doppelt");
    assert!(fx.db.cancel_invoice(credit.id, day("2026-07-02")).is_err(), "Gutschrift nicht stornierbar");
    assert!(fx.db.is_cancelled_invoice(inv.id).unwrap());
    let after = totals(&fx.db.postings(id).unwrap());
    assert_eq!(before.open, after.open, "Saldo bleibt, weil neu offene Positionen entstehen");
    let again = fx.db.close_invoice(id, day("2026-07-02")).unwrap();
    assert_eq!(again.number, "R-2026-000002");
    assert_eq!(again.total_cents, inv.total_cents);
    let credit_lines = fx.db.invoice_lines(credit.id).unwrap();
    assert!(credit_lines.iter().all(|p| p.unit_cents < 0));
}

#[test]
fn invoiced_posting_cannot_be_reversed_and_storno_not_twice() {
    let mut fx = setup();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let first = fx.db.postings(id).unwrap()[0].id;
    fx.db.reverse_posting(first, "Fehlbuchung").unwrap();
    let storno = fx.db.postings(id).unwrap().into_iter().find(|p| p.text.starts_with("Storno:")).unwrap();
    assert!(fx.db.reverse_posting(storno.id, "Test").is_err());
    fx.db.close_invoice(id, day("2026-07-01")).unwrap();
    assert!(fx.db.reverse_posting(first, "Fehlbuchung").is_err());
}

#[test]
fn dirty_or_blocked_room_prevents_checkin() {
    let fx = setup();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.set_housekeeping(fx.room, Housekeeping::Dirty).unwrap();
    assert!(fx.db.check_in(id, day("2026-07-01")).is_err());
    fx.db.set_housekeeping(fx.room, Housekeeping::OutOfOrder).unwrap();
    assert!(fx.db.check_in(id, day("2026-07-01")).is_err());
    fx.db.set_housekeeping(fx.room, Housekeeping::Clean).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
}

#[test]
fn update_reservation_revalidates_and_reprices_open_postings() {
    let fx = setup();
    let a = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-04")).unwrap();
    let b = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-04", "2026-07-06")).unwrap();
    let mut n = NewReservation::from(&fx.db.reservation(a).unwrap().unwrap());
    n.departure = day("2026-07-05");
    assert!(fx.db.update_reservation(a, &n, day("2026-07-01")).is_err(), "kollidiert mit b");
    n.departure = day("2026-07-03");
    fx.db.update_reservation(a, &n, day("2026-07-01")).unwrap();
    assert_eq!(fx.db.reservation(a).unwrap().unwrap().nights(), 2);

    fx.db.check_in(a, day("2026-07-01")).unwrap();
    fx.db.post_lodging(a, day("2026-07-10")).unwrap();
    let mut n = NewReservation::from(&fx.db.reservation(a).unwrap().unwrap());
    n.rate_cents = 9000;
    n.departure = day("2026-07-02");
    fx.db.update_reservation(a, &n, day("2026-07-01")).unwrap();
    let lod: Vec<_> = fx.db.postings(a).unwrap().into_iter().filter(|p| p.kind == "lodging").collect();
    assert_eq!(lod.len(), 1);
    assert_eq!(lod[0].unit_cents, 9000);
    n.arrival = day("2026-06-30");
    assert!(fx.db.update_reservation(a, &n, day("2026-07-01")).is_err(), "Anreise fix nach Check-in");
    let _ = b;
}

#[test]
fn master_data_rules() {
    let fx = setup();
    assert!(fx.db.add_room("101", fx.cat, 1).is_err(), "doppelte Nummer");
    assert_eq!(fx.db.add_room_range(101, 105, fx.cat, 1).unwrap(), 4);
    assert!(fx.db.delete_category(fx.cat).is_err(), "Zimmer hängen dran");
    let empty = fx.db.add_category("Leer", 5000, 1).unwrap();
    fx.db.delete_category(empty).unwrap();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-02")).unwrap();
    assert!(fx.db.delete_room(fx.room).is_err());
    assert!(fx.db.delete_guest(fx.g).is_err());
    let other = fx.db.add_category("Suite", 20000, 2).unwrap();
    assert!(fx.db.update_room(fx.room, "101", other, 1).is_err(), "belegt");
    let _ = id;
}

#[test]
fn guests_merge_and_registration_rule() {
    let mut fx = setup();
    let dup = fx.db.save_guest(&Guest { last_name: "Test".into(), first_name: "Dublette".into(), ..Default::default() }).unwrap();
    let mut n = new(&fx, Some(fx.room), "2026-07-01", "2026-07-02");
    n.guest_id = dup;
    let r = fx.db.create_reservation(&n).unwrap();
    fx.db.merge_guests(fx.g, dup).unwrap();
    assert!(fx.db.guest(dup).unwrap().is_none());
    assert_eq!(fx.db.reservation(r).unwrap().unwrap().guest_id, fx.g);
    assert_eq!(fx.db.guest_stays(fx.g).unwrap().len(), 1);
    assert!(fx.db.merge_guests(fx.g, fx.g).is_err());
    let mut g = fx.db.guest(fx.g).unwrap().unwrap();
    assert!(!g.needs_registration_form());
    g.nationality = "FR".into();
    assert!(g.needs_registration_form());
    assert!(fx.db.save_guest(&Guest::default()).is_err(), "Nachname Pflicht");
}

#[test]
fn reports_and_night_audit() {
    let fx = setup();
    let id = fx.db.create_reservation(&new(&fx, Some(fx.room), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let (posted, issues) = fx.db.run_night_audit(day("2026-07-02")).unwrap();
    assert_eq!(posted, 2, "Logis + Frühstück der 2. Nacht");
    assert!(issues.is_empty());
    assert_eq!(fx.db.last_audit().unwrap(), Some(day("2026-07-02")));
    let (_, issues) = fx.db.run_night_audit(day("2026-07-03")).unwrap();
    assert_eq!(issues.len(), 1, "Abreise überfällig");

    let stats = fx.db.daily_stats(day("2026-07-01"), day("2026-07-03")).unwrap();
    assert_eq!(stats.iter().map(|s| s.occupied).sum::<i64>(), 2);
    let k = kpis(&stats);
    assert_eq!(k.available_nights, 2);
    assert!((k.occupancy_pct - 100.0).abs() < 0.01);
    // 107 € brutto = 100 € netto je Nacht
    assert_eq!(k.adr_cents, 10000);
    assert_eq!(k.revpar_cents, 10000);

    fx.db.add_payment(id, day("2026-07-02"), "Bar", 10000).unwrap();
    fx.db.add_payment(id, day("2026-07-02"), "Karte", 2000).unwrap();
    let pm = fx.db.payments_by_method(day("2026-07-01"), day("2026-07-31")).unwrap();
    assert_eq!(pm.iter().map(|p| p.1).sum::<i64>(), 12000);
    let rv = fx.db.revenue_by_vat(day("2026-07-01"), day("2026-07-31")).unwrap();
    assert_eq!(rv.len(), 1);
    assert_eq!(rv[0].rate, 7);
}

#[test]
fn migration_from_unversioned_v1_database_keeps_data() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.execute_batch(crate::db::SCHEMA_V1).unwrap();
    conn.execute("INSERT INTO guests(last_name) VALUES('Alt')", []).unwrap();
    let db = Db::init(conn).unwrap();
    assert_eq!(db.schema_version().unwrap(), SCHEMA_VERSION);
    let g = db.guest(1).unwrap().unwrap();
    assert_eq!(g.last_name, "Alt");
    assert_eq!(g.nationality, "DE");
    db.set_setting("x", "1").unwrap();
    assert_eq!(db.setting("x").unwrap().as_deref(), Some("1"));
}

#[test]
fn newer_schema_is_refused() {
    let conn = rusqlite::Connection::open_in_memory().unwrap();
    conn.pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
    assert!(Db::init(conn).is_err());
}

#[test]
fn backup_creates_readable_copy_and_refuses_overwrite() {
    let dir = std::env::temp_dir().join(format!("hok-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let fx = setup();
    let path = dir.join("b.db").to_string_lossy().to_string();
    fx.db.backup_to(&path).unwrap();
    assert!(fx.db.backup_to(&path).is_err());
    let copy = Db::open(&path).unwrap();
    assert_eq!(copy.guests("").unwrap().len(), 1);
    assert_eq!(copy.hotel().unwrap().name, "Test");
    drop(copy);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn hotel_requires_name_and_audit_log_is_written() {
    let db = Db::open_memory().unwrap();
    assert!(!db.hotel().unwrap().is_configured());
    assert!(db.save_hotel(&Hotel::default()).is_err());
    db.save_hotel(&Hotel { name: "H".into(), ..Default::default() }).unwrap();
    assert!(db.hotel().unwrap().is_configured());
    assert!(!db.audit_log(10).unwrap().is_empty());
}

#[test]
fn money_helpers() {
    assert_eq!(euro(123456), "1234,56 €");
    assert_eq!(euro(-5), "-0,05 €");
    assert_eq!(VatLine::from_gross(7, -10700).vat, -700);
    assert_eq!(VatLine::from_gross(19, 11900).net, 10000);
}

#[test]
fn demo_seed_works_and_is_never_automatic() {
    let mut db = Db::open_memory().unwrap();
    assert!(db.is_empty().unwrap());
    db.seed_demo(day("2026-07-10")).unwrap();
    assert!(!db.is_empty().unwrap());
    assert!(!db.inhouse().unwrap().is_empty());
}
