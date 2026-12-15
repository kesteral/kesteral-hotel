//! Tests für Schema v3: Rechnungsfenster, Express, Gruppen, Kontingente, Kasse, Gutscheine, Debitoren, Benutzer, CRM, Berichte.

use crate::*;
use chrono::{Duration, NaiveDate};

fn day(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

struct Fx {
    db: Db,
    cat: i64,
    rooms: Vec<i64>,
    g: i64,
}

fn setup() -> Fx {
    let db = Db::open_memory().unwrap();
    db.save_hotel(&Hotel { name: "Test".into(), breakfast_cents: 1800, city_tax_cents: 200, ..Default::default() }).unwrap();
    let cat = db.add_category("DZ", 10000, 2).unwrap();
    let rooms = (101..=104).map(|n| db.add_room(&n.to_string(), cat, 1).unwrap()).collect();
    let g = db.save_guest(&Guest { last_name: "Gast".into(), first_name: "Anna".into(), ..Default::default() }).unwrap();
    Fx { db, cat, rooms, g }
}
fn res(fx: &Fx, room: Option<i64>, a: &str, b: &str) -> NewReservation {
    NewReservation { guest_id: fx.g, room_id: room, category_id: fx.cat, arrival: day(a), departure: day(b), adults: 1, rate_cents: 10700, ..Default::default() }
}

#[test]
fn booker_routes_lodging_to_window_2_and_checkout_needs_all_windows() {
    let mut fx = setup();
    let firm = fx.db.save_guest(&Guest { last_name: "Kontakt".into(), company: "ACME GmbH".into(), street: "Weg 1".into(), ..Default::default() }).unwrap();
    let mut n = res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03");
    n.booker_id = Some(firm);
    let id = fx.db.create_reservation(&n).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    fx.db.add_posting(id, day("2026-07-01"), "extra", "Minibar", 1, 500, 19).unwrap();
    let ps = fx.db.postings(id).unwrap();
    assert!(ps.iter().filter(|p| p.kind == "lodging").all(|p| p.window == 2));
    assert!(ps.iter().filter(|p| p.kind == "citytax").all(|p| p.window == 2));
    assert!(ps.iter().filter(|p| p.text == "Minibar").all(|p| p.window == 1));
    let invs = fx.db.close_all_invoices(id, day("2026-07-02")).unwrap();
    assert_eq!(invs.len(), 2);
    let w2 = invs.iter().find(|i| i.window == 2).unwrap();
    assert!(w2.recipient.contains("ACME GmbH"));
    fx.db.add_payment_window(id, day("2026-07-03"), "Karte", 500, 1).unwrap();
    // Fenster 2 noch offen
    assert!(fx.db.check_out(id, day("2026-07-03")).is_err());
    fx.db.add_payment_window(id, day("2026-07-03"), "Überweisung", w2.total_cents, 2).unwrap();
    fx.db.check_out(id, day("2026-07-03")).unwrap();
}

#[test]
fn express_invoice_only_selected_lines_and_numbers_are_gapless() {
    let mut fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let a = fx.db.add_posting(id, day("2026-07-01"), "extra", "Wein", 1, 3000, 19).unwrap();
    fx.db.add_posting(id, day("2026-07-01"), "extra", "Wasser", 1, 400, 19).unwrap();
    let e1 = fx.db.close_invoice_window(id, 1, Some(&[a]), true, day("2026-07-01")).unwrap();
    assert_eq!(e1.total_cents, 3000);
    assert!(e1.express);
    let e2 = fx.db.close_invoice(id, day("2026-07-01")).unwrap();
    assert_eq!(e1.number, "R-2026-000001");
    assert_eq!(e2.number, "R-2026-000002");
    assert!(fx.db.invoice_lines(e2.id).unwrap().iter().all(|p| p.text != "Wein"));
}

#[test]
fn storno_needs_reason_and_only_once() {
    let fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let p = fx.db.add_posting(id, day("2026-07-01"), "extra", "Bar", 2, 500, 19).unwrap();
    assert!(fx.db.reverse_posting(p, " ").is_err());
    fx.db.reverse_posting(p, "Falsches Zimmer").unwrap();
    assert!(fx.db.reverse_posting(p, "nochmal").is_err());
    let st = fx.db.postings(id).unwrap().into_iter().find(|x| x.text == "Storno: Bar").unwrap();
    assert!(st.extra_text.contains("Falsches Zimmer"));
}

#[test]
fn move_split_discount() {
    let fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    let id2 = fx.db.create_reservation(&res(&fx, Some(fx.rooms[1]), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    fx.db.check_in(id2, day("2026-07-01")).unwrap();
    let p = fx.db.add_posting(id, day("2026-07-01"), "extra", "Dinner", 1, 10000, 19).unwrap();
    let part = fx.db.split_posting(p, 4000, 3).unwrap();
    assert_eq!(fx.db.posting(p).unwrap().unwrap().total_cents(), 6000);
    assert_eq!(fx.db.posting(part).unwrap().unwrap().window, 3);
    fx.db.move_posting(part, id2, 1).unwrap();
    assert_eq!(fx.db.posting(part).unwrap().unwrap().reservation_id, id2);
    let lodging = fx.db.postings(id).unwrap().into_iter().find(|x| x.kind == "lodging").unwrap();
    assert!(fx.db.move_posting(lodging.id, id2, 1).is_err());
    // 10 % Nachlass auf Fenster 1 (Logis 7 % + Dinner 19 %), Kurtaxe ausgenommen
    assert_eq!(fx.db.add_discount(id, 1, 10.0, "Stammgast", day("2026-07-01")).unwrap(), 2);
    let disc: i64 = fx.db.postings(id).unwrap().iter().filter(|x| x.text.starts_with("Stammgast")).map(|x| x.total_cents()).sum();
    assert_eq!(disc, -(1070 + 600));
}

#[test]
fn price_planner_and_extras_are_posted_per_night() {
    let fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-04")).unwrap();
    fx.db.set_price_steps(id, &[(day("2026-07-02"), 8000)]).unwrap();
    assert!(fx.db.set_price_steps(id, &[(day("2026-07-09"), 8000)]).is_err());
    fx.db.add_res_extra(&ResExtra { reservation_id: id, text: "Parkplatz".into(), qty: 1, unit_cents: 1200, vat: 19, daily: true, ..Default::default() }).unwrap();
    fx.db.add_res_extra(&ResExtra { reservation_id: id, text: "Blumen".into(), qty: 1, unit_cents: 3000, vat: 19, daily: false, ..Default::default() }).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    fx.db.post_lodging(id, day("2026-07-03")).unwrap();
    fx.db.post_lodging(id, day("2026-07-03")).unwrap();
    let ps = fx.db.postings(id).unwrap();
    let rates: Vec<i64> = ps.iter().filter(|p| p.kind == "lodging").map(|p| p.unit_cents).collect();
    assert_eq!(rates, vec![10700, 8000, 8000]);
    assert_eq!(ps.iter().filter(|p| p.text.starts_with("Parkplatz")).count(), 3);
    assert_eq!(ps.iter().filter(|p| p.text.starts_with("Blumen")).count(), 1);
}

#[test]
fn articles_reduce_stock_and_low_stock_report() {
    let fx = setup();
    let a = fx.db.save_article(&Article { number: "1".into(), name: "Cola".into(), department: "GAS".into(), price_cents: 350, vat: 19, track_stock: true, stock: 5, min_stock: 4, ..Default::default() }).unwrap();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let p = fx.db.book_article(id, day("2026-07-01"), a, 2, None, "Zimmer").unwrap();
    assert_eq!(fx.db.article(a).unwrap().unwrap().stock, 3);
    assert_eq!(fx.db.low_stock().unwrap().len(), 1);
    fx.db.reverse_posting(p, "Irrtum").unwrap();
    assert_eq!(fx.db.article(a).unwrap().unwrap().stock, 5);
    assert!(fx.db.delete_article(a).is_err());
}

#[test]
fn no_show_frees_capacity_and_tentative_blocks() {
    let fx = setup();
    let ids: Vec<i64> = (0..4).map(|_| fx.db.create_reservation(&res(&fx, None, "2026-07-01", "2026-07-02")).unwrap()).collect();
    assert!(fx.db.create_reservation(&res(&fx, None, "2026-07-01", "2026-07-02")).is_err());
    fx.db.mark_no_show(ids[0], 5000, day("2026-07-01")).unwrap();
    assert_eq!(fx.db.reservation(ids[0]).unwrap().unwrap().status, Status::NoShow);
    let mut t = res(&fx, None, "2026-07-01", "2026-07-02");
    t.status = Status::Tentative;
    fx.db.create_reservation(&t).unwrap();
    assert!(fx.db.create_reservation(&res(&fx, None, "2026-07-01", "2026-07-02")).is_err());
}

#[test]
fn allotment_holds_rooms_until_release() {
    let fx = setup();
    let a = fx.db
        .save_allotment(&Allotment { id: 0, name: "Reiseveranstalter".into(), category_id: fx.cat, from: day("2030-07-01"), to: day("2030-07-10"), rooms: 2, release: Some(day("2030-06-20")) })
        .unwrap();
    // 4 Zimmer, 2 gehalten → nur 2 frei
    assert_eq!(fx.db.free_in_category(fx.cat, day("2030-07-02"), day("2030-07-03"), None).unwrap(), 2);
    let mut n = res(&fx, None, "2030-07-02", "2030-07-03");
    n.allotment_id = Some(a);
    fx.db.create_reservation(&n).unwrap();
    fx.db.create_reservation(&n).unwrap();
    assert!(fx.db.create_reservation(&n).is_err(), "Kontingent ausgeschöpft");
    n.arrival = day("2030-06-30");
    assert!(fx.db.create_reservation(&n).is_err(), "außerhalb des Kontingents");
}

#[test]
fn groups_block_assign_checkin_and_group_invoice() {
    let mut fx = setup();
    let gid = fx.db.save_group(&Group { name: "Chor".into(), status: "definite".into(), invoice_text: "Gruppenpreis".into(), contact_guest_id: Some(fx.g), ..Default::default() }).unwrap();
    let ids = fx.db.create_group_block(gid, &res(&fx, None, "2026-07-01", "2026-07-03"), 3).unwrap();
    assert_eq!(fx.db.group_members(gid).unwrap().len(), 3);
    assert_eq!(fx.db.auto_assign_rooms(&ids).unwrap(), 3);
    assert_eq!(fx.db.group_apply(gid, Some(&ids[..1]), None, Some("VIP"), None, Some("YIELD1")).unwrap(), 1);
    assert_eq!(fx.db.reservation(ids[0]).unwrap().unwrap().res_code, "YIELD1");
    let (ok, errs) = fx.db.group_check_in(gid, day("2026-07-01")).unwrap();
    assert_eq!((ok, errs.len()), (3, 0));
    let inv = fx.db.close_group_invoice(gid, 1, day("2026-07-02")).unwrap();
    assert!(inv.recipient.contains("Gruppe Chor"));
    assert_eq!(inv.note, "Gruppenpreis");
    assert!(inv.reservation_id.is_none());
    fx.db.pay_invoice(inv.id, "Überweisung", inv.total_cents, day("2026-07-02")).unwrap();
    assert_eq!(fx.db.invoice_open(inv.id).unwrap(), 0);
    // Restnacht wird beim Checkout einzeln fakturiert
    for id in &ids {
        fx.db.close_all_invoices(*id, day("2026-07-03")).ok();
        let open = totals(&fx.db.postings(*id).unwrap().into_iter().filter(|p| p.invoice_id.map(|i| i != inv.id).unwrap_or(true)).collect::<Vec<_>>()).open;
        fx.db.add_payment(*id, day("2026-07-03"), "Bar", open).ok();
        fx.db.check_out(*id, day("2026-07-03")).unwrap();
    }
}

#[test]
fn cashbook_vouchers_fx_and_walk_in() {
    let mut fx = setup();
    let today = day("2026-07-01");
    fx.db.cash_move(today, "Wechselgeld", 20000).unwrap();
    let inv = fx.db.walk_in_sale(&[("Kaffee".into(), 2, 300, 19, String::new())], "", "Bar", today).unwrap();
    assert_eq!(inv.total_cents, 600);
    assert_eq!(fx.db.cash_balance(today).unwrap(), 20600);
    assert_eq!(fx.db.cash_close(today, 20500).unwrap(), -100);
    assert!(fx.db.cash_move(today, "nach Abschluss", 100).is_err());
    assert!(fx.db.cash_report(today).unwrap().contains("Kassendifferenz"));

    let v = fx.db.sell_voucher(5000, Some(day("2027-01-01")), "Geschenk", "Karte", today).unwrap();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.check_in(id, today).unwrap();
    assert!(fx.db.redeem_voucher(&v.code, id, 6000, 1, today).is_err());
    fx.db.redeem_voucher(&v.code, id, 2000, 1, today).unwrap();
    assert_eq!(fx.db.voucher(&v.code).unwrap().unwrap().balance_cents, 3000);
    assert!(fx.db.cancel_voucher(&v.code).is_err());

    fx.db.save_currency(&Currency { code: "CHF".into(), name: "Franken".into(), rate: 1.05 }).unwrap();
    let p = fx.db.add_fx_payment(id, today, "Bar", "CHF", 10000, 1).unwrap();
    let p = fx.db.posting(p).unwrap().unwrap();
    assert_eq!(p.total_cents(), -10500);
    assert_eq!((p.currency.as_str(), p.fx_cents), ("CHF", -10000));
}

#[test]
fn debitor_flow_with_reminder() {
    let mut fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let inv = fx.db.close_invoice(id, day("2026-07-02")).unwrap();
    fx.db.to_debitor(inv.id, 14, day("2026-07-02")).unwrap();
    fx.db.check_out(id, day("2026-07-02")).unwrap();
    assert_eq!(fx.db.overdue_debitors(day("2026-07-10")).unwrap().len(), 0);
    let od = fx.db.overdue_debitors(day("2026-07-20")).unwrap();
    assert_eq!(od.len(), 1);
    let txt = fx.db.remind_debitor(od[0].id, day("2026-07-20")).unwrap();
    assert!(txt.contains("1. Zahlungserinnerung") && txt.contains(&inv.number));
    fx.db.debitor_payment(od[0].id, od[0].open_cents, day("2026-07-21")).unwrap();
    assert!(fx.db.debitors(true).unwrap().is_empty());
}

#[test]
fn users_roles_and_login() {
    let fx = setup();
    assert!(!fx.db.users_enabled().unwrap());
    assert!(fx.db.add_user("hk", "Hausdame", Role::Housekeeping, "geheim123").is_err(), "erster muss Supervisor sein");
    let sup = fx.db.add_user("chef", "Chefin", Role::Supervisor, "sehrgeheim").unwrap();
    fx.db.add_user("hk", "Hausdame", Role::Housekeeping, "geheim123").unwrap();
    assert!(fx.db.add_user("x", "X", Role::Reception, "kurz").is_err());
    assert!(fx.db.login("chef", "falsch!!").is_err());
    let u = fx.db.login("CHEF", "sehrgeheim").unwrap();
    assert_eq!(u.role, Role::Supervisor);
    assert!(fx.db.update_user(sup, "Chefin", Role::Reception, true).is_err(), "letzter Supervisor");
    assert!(Role::Housekeeping.can(Perm::Housekeeping) && !Role::Housekeeping.can(Perm::Billing));
    assert!(!Role::Reception.can(Perm::Manager));
    let id = fx.db.create_reservation(&res(&fx, None, "2026-07-01", "2026-07-02")).unwrap();
    assert!(fx.db.reservation_history(id).unwrap().iter().any(|h| h.1 == "Chefin"));
}

#[test]
fn crm_consent_anonymize_birthdays_select_zip() {
    let fx = setup();
    let g = fx.db
        .save_guest(&Guest { last_name: "Meier".into(), email: "m@example.org".into(), zip: "80331".into(), country: "DE".into(), birthdate: "05.07.1980".into(), mail: ["NEWS".into(), "".into(), "".into(), "".into(), "".into()], ..Default::default() })
        .unwrap();
    assert_eq!(fx.db.lookup_zip("80331", "DE").unwrap().unwrap().1, "Bayern");
    assert!(fx.db.lookup_zip("80331", "DE").unwrap().unwrap().0.is_empty() == false);
    fx.db.record_consent(g, "marketing", true, "Formular am Empfang").unwrap();
    assert!(fx.db.guest(g).unwrap().unwrap().consent_marketing);
    let sel = fx.db.select_guests(&GuestFilter { mail_code: "NEWS".into(), consent_only: true, with_email: true, ..Default::default() }).unwrap();
    assert_eq!(sel.len(), 1);
    assert!(guests_csv(&sel).contains("Meier"));
    assert_eq!(fx.db.birthdays(day("2026-07-01"), 10).unwrap().len(), 1);
    assert!(fx.db.guest_data_export(g).unwrap().contains("Formular am Empfang"));
    fx.db.link_guests(fx.g, g, "Ehepartner").unwrap();
    assert_eq!(fx.db.guest_links(g).unwrap().len(), 1);
    assert_eq!(fx.db.orphan_guests().unwrap().len(), 2);
    fx.db.anonymize_guest(g).unwrap();
    let a = fx.db.guest(g).unwrap().unwrap();
    assert!(a.anonymized && a.email.is_empty());
    assert!(fx.db.guests("Meier").unwrap().is_empty());
}

#[test]
fn retention_deletes_or_anonymizes_old_addresses() {
    let fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2018-07-01", "2018-07-02")).unwrap();
    fx.db.cancel_reservation(id).unwrap();
    let lone = fx.db.save_guest(&Guest { last_name: "Alt".into(), ..Default::default() }).unwrap();
    assert_eq!(fx.db.apply_retention(5, day("2026-07-01")).unwrap(), 2);
    assert!(fx.db.guest(lone).unwrap().is_none());
    assert!(fx.db.guest(fx.g).unwrap().unwrap().anonymized);
}

#[test]
fn messages_appointments_notebook_templates() {
    let fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.add_message(Some(id), "Bitte Rückruf").unwrap();
    assert_eq!(fx.db.messages(Some(id), true).unwrap().len(), 1);
    assert!(fx.db.add_appointment("morgen", "x").is_err());
    fx.db.add_appointment("2026-07-01 09:30", "Lieferant").unwrap();
    assert_eq!(fx.db.due_appointments("2026-07-01 09:29").unwrap().len(), 0);
    assert_eq!(fx.db.due_appointments("2026-07-01 09:30").unwrap().len(), 1);
    fx.db.add_note("Schlüssel 104 fehlt").unwrap();
    let n = fx.db.notes(false).unwrap();
    fx.db.archive_note(n[0].0).unwrap();
    assert_eq!(fx.db.notes(true).unwrap().len(), 1);
    fx.db.ensure_default_templates().unwrap();
    let t = fx.db.templates().unwrap().into_iter().find(|t| t.lang == "en" && t.name == "Reservierungsbestätigung").unwrap();
    let (subj, body) = fx.db.fill_template(&t, id).unwrap();
    assert!(subj.contains(&id.to_string()));
    assert!(body.contains("01/07/2026") && body.contains("2 nights"));
}

#[test]
fn meeting_rooms_with_division_conflicts() {
    let fx = setup();
    let hall = fx.db.save_meeting_room(&MeetingRoom { name: "Saal".into(), capacity: 100, ..Default::default() }).unwrap();
    let a = fx.db.save_meeting_room(&MeetingRoom { name: "Saal A".into(), capacity: 50, parent_id: Some(hall), ..Default::default() }).unwrap();
    let b = fx.db.save_meeting_room(&MeetingRoom { name: "Saal B".into(), capacity: 50, parent_id: Some(hall), ..Default::default() }).unwrap();
    let ev = |room, f: &str, t: &str| Event { room_id: room, date: day("2026-07-01"), from_time: f.into(), to_time: t.into(), title: "X".into(), status: "definite".into(), ..Default::default() };
    fx.db.save_event(&ev(a, "09:00", "12:00")).unwrap();
    fx.db.save_event(&ev(b, "09:00", "12:00")).unwrap();
    assert!(fx.db.save_event(&ev(hall, "11:00", "13:00")).is_err());
    fx.db.save_event(&ev(hall, "12:00", "13:00")).unwrap();
    assert!(fx.db.save_event(&ev(a, "10:00", "09:00")).is_err());
}

#[test]
fn night_audit_helpers_and_business_date() {
    let fx = setup();
    let mut opt = res(&fx, None, "2026-07-05", "2026-07-06");
    opt.status = Status::Option;
    opt.option_until = Some(day("2026-07-01"));
    fx.db.create_reservation(&opt).unwrap();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let issues = fx.db.audit_issues(day("2026-07-02")).unwrap();
    assert!(issues.iter().any(|i| i.contains("Abreise überfällig")));
    assert!(issues.iter().any(|i| i.contains("Option abgelaufen")));
    fx.db.extend_one_night(id, day("2026-07-02")).unwrap();
    assert_eq!(fx.db.reservation(id).unwrap().unwrap().departure, day("2026-07-03"));
    fx.db.run_night_audit(day("2026-07-02")).unwrap();
    assert_eq!(fx.db.business_date(day("2030-01-01")).unwrap(), day("2026-07-03"));
}

#[test]
fn invoice_address_correction_keeps_amounts() {
    let mut fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-02")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    let inv = fx.db.close_invoice(id, day("2026-07-01")).unwrap();
    fx.db.correct_invoice_address(inv.id, "Neue Firma AG\nStraße 5", "").unwrap();
    let after = fx.db.invoice(inv.id).unwrap().unwrap();
    assert_eq!(after.total_cents, inv.total_cents);
    assert!(after.recipient.starts_with("Neue Firma AG"));
    assert!(fx.db.invoice_text_ex(&after, true).unwrap().contains("Neue Firma AG"));
}

#[test]
fn all_reports_run_and_codes_statistics() {
    let mut fx = setup();
    fx.db.save_origin_code(&OriginCode { code: "OTA".into(), name: "Portal".into(), commission_pct: 15.0 }).unwrap();
    let mut n = res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03");
    n.origin_code = "OTA".into();
    let id = fx.db.create_reservation(&n).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    fx.db.close_all_invoices(id, day("2026-07-02")).unwrap();
    for (rid, _, _) in REPORTS {
        let t = fx.db.run_report(rid, day("2026-07-01"), day("2026-07-31")).unwrap_or_else(|e| panic!("{rid}: {e}"));
        assert!(!t.columns.is_empty() && !t.rows.is_empty(), "{rid}");
        assert!(t.to_csv().starts_with('\u{feff}'));
    }
    let t = fx.db.run_report("origin", day("2026-07-01"), day("2026-07-31")).unwrap();
    let row = t.rows.iter().find(|r| r[0] == "OTA").unwrap();
    assert_eq!(row[2], "2");
    assert!(row[6].starts_with("32,10 €"), "15 % von 214,00 €: {}", row[6]);
    fx.db.toggle_report_favorite("manager").unwrap();
    assert_eq!(fx.db.report_favorites().unwrap(), vec!["manager".to_string()]);
    fx.db.set_report_stack("vor", &["arrivals".into(), "inhouse".into()]).unwrap();
    assert_eq!(fx.db.report_stack("vor").unwrap().len(), 2);
    let _ = Duration::days(1);
}

#[test]
fn maintenance_runs() {
    let fx = setup();
    let out = fx.db.maintenance().unwrap();
    assert!(out[0].contains("ok"));
}

#[test]
fn xrechnung_and_datev_exports() {
    let mut fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    fx.db.check_in(id, day("2026-07-01")).unwrap();
    fx.db.add_posting(id, day("2026-07-01"), "extra", "Wein & <Käse>", 1, 2380, 19).unwrap();
    let inv = fx.db.close_all_invoices(id, day("2026-07-02")).unwrap().remove(0);
    let xml = fx.db.xrechnung(&inv).unwrap();
    assert!(xml.contains("Wein &amp; &lt;Käse&gt;"));
    assert!(xml.contains("<ram:TypeCode>380</ram:TypeCode>"));
    // Summen: Brutto der Rechnung = GrandTotal
    assert!(xml.contains(&format!("<ram:GrandTotalAmount>{}.{:02}</ram:GrandTotalAmount>", inv.total_cents / 100, inv.total_cents % 100)), "{xml}");
    let dir = std::env::temp_dir().join(format!("hk-xr-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let f = dir.join("r.xml");
    std::fs::write(&f, &xml).unwrap();
    if let Ok(out) = std::process::Command::new("xmllint").arg("--noout").arg(&f).output() {
        assert!(out.status.success(), "XML nicht wohlgeformt: {}", String::from_utf8_lossy(&out.stderr));
    }
    fx.db.add_payment(id, day("2026-07-02"), "Bar", 1000).unwrap();
    let csv = fx.db.datev_export(day("2026-07-01"), day("2026-07-31")).unwrap();
    assert!(csv.starts_with("\"EXTF\";700;21;\"Buchungsstapel\""));
    assert!(csv.contains(";8300;") && csv.contains(";8400;") && csv.contains(";1000;10000;"));
}

#[test]
fn required_codes_are_enforced() {
    let fx = setup();
    fx.db.set_codes_required(true, false).unwrap();
    assert!(fx.db.create_reservation(&res(&fx, None, "2026-07-01", "2026-07-02")).is_err());
    let mut n = res(&fx, None, "2026-07-01", "2026-07-02");
    n.market_code = "GE".into();
    fx.db.create_reservation(&n).unwrap();
}

#[test]
fn business_package_splits_by_vat_and_campaigns() {
    let fx = setup();
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-07-01", "2026-07-03")).unwrap();
    let room = fx.db.save_article(&Article { number: "B1".into(), name: "Tagungsraum".into(), department: "SON".into(), price_cents: 6000, vat: 19, ..Default::default() }).unwrap();
    let food = fx.db.save_article(&Article { number: "B2".into(), name: "Verpflegung".into(), department: "GAS".into(), price_cents: 4000, vat: 7, ..Default::default() }).unwrap();
    let pack = fx.db.save_article(&Article { number: "BP".into(), name: "Business-Paket".into(), department: "SON".into(), price_cents: 9900, vat: 19, ..Default::default() }).unwrap();
    fx.db.set_article_part(pack, room, 6000).unwrap();
    fx.db.set_article_part(pack, food, 4000).unwrap();
    assert!(fx.db.set_article_part(pack, pack, 1).is_err());
    fx.db.book_article(id, day("2026-07-01"), pack, 1, None, "").unwrap();
    let ps: Vec<Posting> = fx.db.postings(id).unwrap().into_iter().filter(|p| p.text.starts_with("Business-Paket")).collect();
    assert_eq!(ps.len(), 2);
    assert_eq!(ps.iter().map(|p| p.total_cents()).sum::<i64>(), 9900);
    assert!(ps.iter().any(|p| p.vat == 7) && ps.iter().any(|p| p.vat == 19));
    let c = Campaign { name: "Sommer".into(), start: day("2026-06-01"), end: day("2026-06-30"), status: "geplant".into(), ..Default::default() };
    let cid = fx.db.save_campaign(&c).unwrap();
    assert_eq!(fx.db.campaigns().unwrap()[0].id, cid);
    assert!(fx.db.save_campaign(&Campaign { name: "x".into(), start: day("2026-06-02"), end: day("2026-06-01"), ..Default::default() }).is_err());
    let _ = fx.db.campaign_bookings(&c, "WEB").unwrap();
}

#[test]
fn owner_statement_shares_net_lodging() {
    let fx = setup();
    let o = fx.db.save_owner(&Owner { name: "Familie Berg".into(), share_pct: 70.0, ..Default::default() }).unwrap();
    fx.db.set_room_owner(fx.rooms[0], Some(o)).unwrap();
    assert_eq!(fx.db.room_owner(fx.rooms[0]).unwrap(), Some(o));
    let id = fx.db.create_reservation(&res(&fx, Some(fx.rooms[0]), "2026-08-01", "2026-08-03")).unwrap();
    fx.db.add_posting(id, day("2026-08-01"), "lodging", "Logis", 1, 10700, 7).unwrap();
    fx.db.add_posting(id, day("2026-08-02"), "lodging", "Logis", 1, 10700, 7).unwrap();
    let (t, share) = fx.db.owner_statement(o, day("2026-08-01"), day("2026-08-31")).unwrap();
    assert_eq!(t.rows.len(), 1);
    assert_eq!(share, 14000); // 70 % von 200,00 netto
    assert!(fx.db.save_owner(&Owner { name: "X".into(), share_pct: 120.0, ..Default::default() }).is_err());
}
