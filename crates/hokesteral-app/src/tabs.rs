//! Weitere Reiter: Listenbibliothek, Gruppen, Kasse (Kassenbuch, Gutscheine, Debitoren, Passanten), Büro (Nachrichten,
//! Termine, Übergabebuch, Vorlagen, Datenschutz, Mailing) und Stammdaten (Preiscodes, Artikel, Finanzwege, Codes, Kontingente,
//! Verbindungszimmer, Währungen, Tagungsräume, Benutzer).

use crate::paths::{fmt_input, parse_euro};
use crate::{date_button, App};
use chrono::{Duration, Local, NaiveDate};
use eframe::egui::{self, Color32, RichText};
use hokesteral_core::*;

pub(crate) struct XState {
    pub f: crate::folio::FolioState,
    pub wp: crate::prefs::Workplace,
    pub pkg_part: i64,
    pub pkg_share: String,
    pub camp: Campaign,
    pub owner: Owner,
    pub mobile: Option<crate::mobile::Server>,
    pub express_open: bool,
    pub express_name: String,
    pub show_company: bool,
    pub plan_search: String,
    pub help_open: bool,
    pub sign: Option<(i64, Vec<Vec<(f32, f32)>>)>,
    pub help_q: String,
    pub card: Card,
    // Listen
    pub report: String,
    pub table: Option<Table>,
    pub list_filter: String,
    // Gruppen
    pub group: Option<i64>,
    pub group_form: Group,
    pub group_rooms: String,
    pub group_cat: i64,
    pub group_arr: NaiveDate,
    pub group_dep: NaiveDate,
    pub group_rate: String,
    pub group_text: String,
    pub group_code: String,
    // Kasse
    pub cash_day: NaiveDate,
    pub cash_text: String,
    pub cash_amount: String,
    pub cash_counted: String,
    pub voucher_value: String,
    pub voucher_code: String,
    pub walkin_text: String,
    pub walkin_amount: String,
    pub walkin_vat: i64,
    pub walkin_method: String,
    pub walkin_items: Vec<(String, i64, i64, i64, String)>,
    pub debitor_amount: String,
    // Büro
    pub message: String,
    pub appt_due: String,
    pub appt_text: String,
    pub note: String,
    pub show_archive: bool,
    pub tpl: Template,
    pub retention_years: String,
    pub mailing: GuestFilter,
    pub mailing_result: Vec<Guest>,
    // Stammdaten
    pub pc: PriceCode,
    pub pc_price: String,
    pub art: Article,
    pub art_price: String,
    pub pm: PayMethod,
    pub mc: Code,
    pub oc: OriginCode,
    pub oc_pct: String,
    pub allot_name: String,
    pub allot_cat: i64,
    pub allot_from: NaiveDate,
    pub allot_to: NaiveDate,
    pub allot_rooms: String,
    pub allot_release: String,
    pub link_a: i64,
    pub link_b: i64,
    pub cur: Currency,
    pub cur_rate: String,
    pub mr: MeetingRoom,
    pub mr_price: String,
    pub ev: Event,
    pub ev_price: String,
    pub ev_day: NaiveDate,
    pub tax_pct: String,
    pub dep_code: String,
    pub dep_name: String,
    pub user_login: String,
    pub user_name: String,
    pub user_role: usize,
    pub user_pw: String,
    pub stock_delta: String,
}

impl XState {
    pub fn new(today: NaiveDate) -> Self {
        XState {
            f: Default::default(),
            wp: crate::prefs::Workplace::load(),
            pkg_part: 0,
            pkg_share: String::new(),
            camp: Campaign::default(),
            owner: Owner::default(),
            mobile: None,
            express_open: false,
            express_name: String::new(),
            show_company: false,
            plan_search: String::new(),
            help_open: false,
            sign: None,
            help_q: String::new(),
            card: Card::default(),
            report: "arrivals".into(),
            table: None,
            list_filter: String::new(),
            group: None,
            group_form: Group { status: "definite".into(), ..Default::default() },
            group_rooms: "5".into(),
            group_cat: 0,
            group_arr: today,
            group_dep: today + Duration::days(1),
            group_rate: String::new(),
            group_text: String::new(),
            group_code: String::new(),
            cash_day: today,
            cash_text: String::new(),
            cash_amount: String::new(),
            cash_counted: String::new(),
            voucher_value: String::new(),
            voucher_code: String::new(),
            walkin_text: String::new(),
            walkin_amount: String::new(),
            walkin_vat: VAT_STANDARD,
            walkin_method: "Bar".into(),
            walkin_items: vec![],
            debitor_amount: String::new(),
            message: String::new(),
            appt_due: format!("{} 09:00", today),
            appt_text: String::new(),
            note: String::new(),
            show_archive: false,
            tpl: Template { lang: "de".into(), ..Default::default() },
            retention_years: "10".into(),
            mailing: GuestFilter::default(),
            mailing_result: vec![],
            pc: PriceCode::default(),
            pc_price: String::new(),
            art: Article { vat: VAT_STANDARD, ..Default::default() },
            art_price: String::new(),
            pm: PayMethod { copies: 1, kind: "cash".into(), ..Default::default() },
            mc: Code::default(),
            oc: OriginCode::default(),
            oc_pct: "0".into(),
            allot_name: String::new(),
            allot_cat: 0,
            allot_from: today,
            allot_to: today + Duration::days(7),
            allot_rooms: "2".into(),
            allot_release: String::new(),
            link_a: 0,
            link_b: 0,
            cur: Currency { code: String::new(), name: String::new(), rate: 1.0 },
            cur_rate: String::new(),
            mr: MeetingRoom::default(),
            mr_price: String::new(),
            ev: Event { from_time: "09:00".into(), to_time: "17:00".into(), status: "definite".into(), ..Default::default() },
            ev_price: String::new(),
            ev_day: today,
            tax_pct: String::new(),
            dep_code: String::new(),
            dep_name: String::new(),
            user_login: String::new(),
            user_name: String::new(),
            user_role: 2,
            user_pw: String::new(),
            stock_delta: String::new(),
        }
    }
}

/// Welche Reiter eine Rolle sehen darf.
pub(crate) fn tab_allowed(role: Role, t: crate::Tab) -> bool {
    use crate::Tab::*;
    let p = match t {
        Housekeeping => Perm::Housekeeping,
        Reports | Lists => Perm::Reports,
        Cash => Perm::Cash,
        Master | Settings => Perm::Settings,
        Guests | Office => Perm::Guests,
        _ => Perm::Reservations,
    };
    role.can(p)
}

const ROLES: [Role; 4] = [Role::Supervisor, Role::Manager, Role::Reception, Role::Housekeeping];

/// Zeigt eine Berichtstabelle (scrollbar).
pub(crate) fn show_table(ui: &mut egui::Ui, t: &Table, id: &str) {
    ui.strong(&t.title);
    egui::ScrollArea::both().id_salt(id).max_height(ui.available_height() - 10.0).auto_shrink([false, true]).show(ui, |ui| {
        egui::Grid::new(id).striped(true).spacing([14.0, 4.0]).show(ui, |ui| {
            for c in &t.columns {
                ui.strong(c);
            }
            ui.end_row();
            for r in &t.rows {
                for c in r {
                    ui.label(c);
                }
                ui.end_row();
            }
            if !t.sums.is_empty() {
                for c in &t.sums {
                    ui.strong(c);
                }
                ui.end_row();
            }
        });
    });
}

fn section(ui: &mut egui::Ui, title: &str, open: bool, f: impl FnOnce(&mut egui::Ui)) {
    egui::CollapsingHeader::new(RichText::new(title).strong()).default_open(open).show(ui, f);
}

impl App {
    pub fn login_screen(&mut self, ui: &mut egui::Ui) {
        ui.vertical_centered(|ui| {
            ui.add_space(80.0);
            ui.heading("HoKesteral – Anmeldung");
            ui.add_space(10.0);
            ui.add(egui::TextEdit::singleline(&mut self.x.user_login).hint_text("Anmeldename").desired_width(220.0));
            let pw = ui.add(egui::TextEdit::singleline(&mut self.x.user_pw).password(true).hint_text("Passwort").desired_width(220.0));
            let enter = pw.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            if ui.button("Anmelden").clicked() || enter {
                let res = self.db.login(&self.x.user_login.clone(), &self.x.user_pw.clone());
                self.x.user_pw.clear();
                if let Some(u) = self.report(res) {
                    self.ok(&format!("Willkommen, {}", u.name));
                    self.user = Some(u);
                    self.x.user_login.clear();
                }
            }
            if let Some((true, m)) = &self.msg {
                ui.colored_label(Color32::from_rgb(235, 100, 100), m.clone());
            }
        });
    }

    // ================================================================ Listen

    pub fn lists_tab(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.heading("Listen und Statistiken");
            ui.label(format!("({} Berichte)", REPORTS.len()));
            ui.separator();
            ui.label("Von");
            date_button(ui, "list_from", &mut self.r.from);
            ui.label("bis");
            date_button(ui, "list_to", &mut self.r.to);
            if self.r.to < self.r.from {
                self.r.to = self.r.from;
            }
        });
        let favs = self.db.report_favorites().unwrap_or_default();
        egui::Panel::left("report_list").min_size(300.0).show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Suche:");
                ui.text_edit_singleline(&mut self.x.list_filter);
            });
            egui::ScrollArea::vertical().id_salt("replist").show(ui, |ui| {
                if !favs.is_empty() {
                    ui.strong("Favoriten");
                    for f in &favs {
                        if let Some((id, _, title)) = REPORTS.iter().find(|r| r.0 == f) {
                            if ui.selectable_label(self.x.report == *id, format!("★ {title}")).clicked() {
                                self.x.report = id.to_string();
                                self.x.table = None;
                            }
                        }
                    }
                    ui.separator();
                }
                let mut last = "";
                let filt = self.x.list_filter.to_lowercase();
                for (id, cat, title) in REPORTS {
                    if !filt.is_empty() && !title.to_lowercase().contains(&filt) && !cat.to_lowercase().contains(&filt) {
                        continue;
                    }
                    if *cat != last {
                        ui.add_space(4.0);
                        ui.strong(*cat);
                        last = cat;
                    }
                    if ui.selectable_label(self.x.report == *id, *title).clicked() {
                        self.x.report = id.to_string();
                        self.x.table = None;
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                if ui.button("Anzeigen").clicked() || self.x.table.is_none() {
                    let res = self.db.run_report(&self.x.report, self.r.from, self.r.to);
                    self.x.table = self.report(res);
                }
                let is_fav = favs.contains(&self.x.report);
                if ui.button(if is_fav { "★ Favorit entfernen" } else { "☆ Als Favorit" }).clicked() {
                    let res = self.db.toggle_report_favorite(&self.x.report);
                    self.report(res);
                }
                if let Some(t) = &self.x.table {
                    let (csv, pdf, name) = (t.to_csv(), hokesteral_core::pdf::table_pdf(&self.hotel, t), self.x.report.clone());
                    if ui.button("CSV (Excel)").clicked() {
                        self.save_and_open(&format!("{name}-{}.csv", self.r.from), csv.into_bytes());
                    }
                    if ui.button("PDF / Drucken").clicked() {
                        self.save_and_open(&format!("{name}-{}.pdf", self.r.from), pdf);
                    }
                }
                ui.separator();
                for (stack, label) in [("vor", "Stapel vor Abschluss"), ("nach", "Stapel nach Abschluss")] {
                    let mut s = self.db.report_stack(stack).unwrap_or_default();
                    let inside = s.contains(&self.x.report);
                    if ui.selectable_label(inside, label).on_hover_text("Bericht in diesen Automatikstapel aufnehmen").clicked() {
                        if inside {
                            s.retain(|x| x != &self.x.report);
                        } else {
                            s.push(self.x.report.clone());
                        }
                        let res = self.db.set_report_stack(stack, &s);
                        self.report(res);
                    }
                }
            });
            if self.x.report == "year_compare" {
                self.year_chart(ui);
            }
            if let Some(t) = &self.x.table {
                show_table(ui, t, "report_table");
            }
        });
    }

    /// Jahresvergleich als Balkendiagramm (Auslastung) mit Linie (Durchschnittspreis).
    fn year_chart(&mut self, ui: &mut egui::Ui) {
        let y = chrono::Datelike::year(&self.r.to);
        let a = self.db.monthly_series(y).unwrap_or_default();
        let b = self.db.monthly_series(y - 1).unwrap_or_default();
        let (resp, p) = ui.allocate_painter(egui::vec2(ui.available_width().min(760.0), 200.0), egui::Sense::hover());
        let r = resp.rect;
        let vis = ui.visuals().clone();
        p.rect_stroke(r, 2.0, egui::Stroke::new(0.5, vis.weak_text_color()), egui::StrokeKind::Inside);
        let bw = r.width() / 12.0;
        let max_adr = a.iter().chain(b.iter()).map(|x| x.2).max().unwrap_or(1).max(1) as f32;
        let mut line_a = vec![];
        for i in 0..12 {
            let x = r.left() + i as f32 * bw;
            for (k, (s, col)) in [(&b, Color32::from_rgb(120, 120, 140)), (&a, Color32::from_rgb(70, 130, 200))].iter().enumerate() {
                let occ = s.get(i).map(|v| v.1).unwrap_or(0.0) as f32;
                let h = (r.height() - 20.0) * occ / 100.0;
                let bx = x + 6.0 + k as f32 * (bw - 12.0) / 2.0;
                p.rect_filled(egui::Rect::from_min_max(egui::pos2(bx, r.bottom() - 16.0 - h), egui::pos2(bx + (bw - 12.0) / 2.0 - 1.0, r.bottom() - 16.0)), 1.0, *col);
            }
            let adr = a.get(i).map(|v| v.2).unwrap_or(0) as f32;
            line_a.push(egui::pos2(x + bw / 2.0, r.bottom() - 16.0 - (r.height() - 30.0) * adr / max_adr));
            p.text(egui::pos2(x + bw / 2.0, r.bottom() - 7.0), egui::Align2::CENTER_CENTER, format!("{:02}", i + 1), egui::FontId::proportional(11.0), vis.text_color());
        }
        p.add(egui::Shape::line(line_a, egui::Stroke::new(2.0, Color32::from_rgb(230, 160, 60))));
        ui.horizontal(|ui| {
            ui.colored_label(Color32::from_rgb(70, 130, 200), format!("■ Auslastung {y}"));
            ui.colored_label(Color32::from_rgb(120, 120, 140), format!("■ Auslastung {}", y - 1));
            ui.colored_label(Color32::from_rgb(230, 160, 60), format!("— Durchschnittspreis {y}"));
        });
    }

    // ================================================================ Gruppen

    pub fn groups_tab(&mut self, ui: &mut egui::Ui) {
        let groups = self.db.groups().unwrap_or_default();
        egui::Panel::left("group_list").min_size(260.0).show(ui, |ui| {
            ui.heading("Gruppen");
            if ui.button("+ Neue Gruppe").clicked() {
                self.x.group = None;
                self.x.group_form = Group { status: "definite".into(), ..Default::default() };
            }
            egui::ScrollArea::vertical().id_salt("groups").show(ui, |ui| {
                for g in &groups {
                    let n = self.db.group_members(g.id).map(|m| m.len()).unwrap_or(0);
                    if ui.selectable_label(self.x.group == Some(g.id), format!("{} ({n} Zi.)", g.name)).clicked() {
                        self.x.group = Some(g.id);
                        self.x.group_form = g.clone();
                    }
                }
            });
        });
        egui::CentralPanel::default().show(ui, |ui| {
            egui::ScrollArea::vertical().id_salt("group_detail").show(ui, |ui| self.group_detail(ui));
        });
    }

    fn group_detail(&mut self, ui: &mut egui::Ui) {
        let g = &mut self.x.group_form;
        egui::Grid::new("group_form").num_columns(2).show(ui, |ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut g.name);
            ui.end_row();
            ui.label("Bemerkung");
            ui.text_edit_singleline(&mut g.remark);
            ui.end_row();
            ui.label("Rechnungstext");
            ui.text_edit_singleline(&mut g.invoice_text);
            ui.end_row();
            ui.label("Reservierungscode");
            ui.text_edit_singleline(&mut g.res_code);
            ui.end_row();
        });
        let mut contact = self.x.group_form.contact_guest_id;
        self.guest_picker(ui, "group_contact", "Kontakt/Rechnung an", &mut contact);
        self.x.group_form.contact_guest_id = contact;
        if ui.button("Gruppe speichern").clicked() {
            let res = self.db.save_group(&self.x.group_form);
            if let Some(id) = self.report(res) {
                self.x.group = Some(id);
                self.x.group_form.id = id;
                self.ok("Gruppe gespeichert");
            }
        }
        let Some(gid) = self.x.group else { return };
        ui.separator();
        section(ui, "Zimmer für die Gruppe anlegen", false, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Anzahl");
                ui.add(egui::TextEdit::singleline(&mut self.x.group_rooms).desired_width(40.0));
                egui::ComboBox::from_id_salt("group_cat").selected_text(self.cat_name(self.x.group_cat)).show_ui(ui, |ui| {
                    for c in &self.cats {
                        ui.selectable_value(&mut self.x.group_cat, c.id, &c.name);
                    }
                });
                date_button(ui, "g_arr", &mut self.x.group_arr);
                date_button(ui, "g_dep", &mut self.x.group_dep);
                ui.label("Preis");
                ui.add(egui::TextEdit::singleline(&mut self.x.group_rate).desired_width(70.0));
            });
        });
        if ui.button("Zimmer anlegen").clicked() {
            let n: i64 = self.x.group_rooms.trim().parse().unwrap_or(0);
            let cat = self.cats.iter().find(|c| c.id == self.x.group_cat).cloned();
            match (cat, self.x.group_form.contact_guest_id) {
                (None, _) => self.err("Bitte eine Kategorie wählen"),
                (_, None) => self.err("Bitte zuerst einen Kontakt wählen und die Gruppe speichern"),
                (Some(c), Some(guest)) => {
                    let rate = parse_euro(&self.x.group_rate).unwrap_or(c.price_cents);
                    let t = NewReservation {
                        guest_id: guest,
                        category_id: c.id,
                        arrival: self.x.group_arr,
                        departure: self.x.group_dep,
                        adults: 1,
                        rate_cents: rate,
                        ..Default::default()
                    };
                    let res = self.db.create_group_block(gid, &t, n);
                    if let Some(ids) = self.report(res) {
                        self.ok(&format!("{} Reservierungen angelegt", ids.len()));
                    }
                }
            }
        }
        let members = self.db.group_members(gid).unwrap_or_default();
        ui.separator();
        ui.horizontal_wrapped(|ui| {
            ui.strong(format!("Mitglieder ({})", members.len()));
            if ui.button("Zimmer automatisch zuteilen").clicked() {
                let ids: Vec<i64> = members.iter().map(|m| m.id).collect();
                let res = self.db.auto_assign_rooms(&ids);
                if let Some(n) = self.report(res) {
                    self.ok(&format!("{n} Zimmer zugeteilt"));
                }
            }
            if ui.button("Gruppen-Check-in").clicked() {
                let res = self.db.group_check_in(gid, self.today);
                if let Some((n, errs)) = self.report(res) {
                    if errs.is_empty() { self.ok(&format!("{n} eingecheckt")) } else { self.err(&format!("{n} eingecheckt, Probleme: {}", errs.join("; "))) }
                }
            }
            if ui.button("Gruppenrechnung").clicked() {
                let res = self.db.close_group_invoice(gid, 1, self.today);
                if let Some(inv) = self.report(res) {
                    self.ok(&format!("Gruppenrechnung {} erstellt", inv.number));
                    let t = self.db.invoice_text(&inv).unwrap_or_default();
                    self.invoice_view = Some(t);
                }
            }
            if ui.button("Gruppe stornieren").clicked() {
                let res = self.db.group_cancel(gid);
                if let Some((n, errs)) = self.report(res) {
                    if errs.is_empty() { self.ok(&format!("{n} storniert")) } else { self.err(&format!("{n} storniert, Probleme: {}", errs.join("; "))) }
                }
            }
        });
        ui.horizontal_wrapped(|ui| {
            ui.label("Für alle offenen: Rechnungstext");
            ui.add(egui::TextEdit::singleline(&mut self.x.group_text).desired_width(160.0));
            ui.label("Res.-Code");
            ui.add(egui::TextEdit::singleline(&mut self.x.group_code).desired_width(80.0));
            if ui.button("Übernehmen").clicked() {
                let (t, c) = (self.x.group_text.clone(), self.x.group_code.clone());
                let res = self.db.group_apply(gid, None, None, None, (!t.is_empty()).then_some(t.as_str()), (!c.is_empty()).then_some(c.as_str()));
                if let Some(n) = self.report(res) {
                    self.ok(&format!("{n} Reservierungen geändert"));
                }
            }
        });
        egui::Grid::new("members").striped(true).show(ui, |ui| {
            for h in ["Nr.", "Gast", "Zimmer", "Anreise", "Abreise", "Status", ""] {
                ui.strong(h);
            }
            ui.end_row();
            for m in &members {
                ui.label(m.id.to_string());
                ui.label(self.guest_name(m.guest_id));
                ui.label(self.room_no(m.room_id));
                ui.label(date_de(m.arrival));
                ui.label(date_de(m.departure));
                ui.label(m.status.label());
                if ui.small_button("Öffnen").clicked() {
                    self.selected = Some(m.id);
                    self.tab = crate::Tab::Reservations;
                }
                ui.end_row();
            }
        });
        for inv in self.db.group_invoices(gid).unwrap_or_default() {
            ui.horizontal(|ui| {
                ui.label(format!("{} {} offen {}", inv.number, euro(inv.total_cents), euro(self.db.invoice_open(inv.id).unwrap_or(0))));
                if ui.small_button("Bezahlt (Überweisung)").clicked() {
                    let open = self.db.invoice_open(inv.id).unwrap_or(0);
                    let res = self.db.pay_invoice(inv.id, "Überweisung", open, self.today);
                    self.report(res);
                }
            });
        }
    }

    /// Auswahl einer Adresse per Suche.
    pub fn guest_picker(&mut self, ui: &mut egui::Ui, salt: &str, label: &str, value: &mut Option<i64>) {
        ui.horizontal(|ui| {
            ui.label(label);
            let name = value.map(|g| self.guest_name(g)).unwrap_or_else(|| "(keine)".into());
            let id = ui.make_persistent_id(salt);
            let mut q: String = ui.data_mut(|d| d.get_temp::<String>(id).unwrap_or_default());
            egui::ComboBox::from_id_salt(salt).selected_text(name).width(240.0).show_ui(ui, |ui| {
                ui.text_edit_singleline(&mut q);
                if ui.selectable_label(value.is_none(), "(keine)").clicked() {
                    *value = None;
                }
                for g in self.db.guests(&q).unwrap_or_default().into_iter().take(40) {
                    let t = if g.company.is_empty() { g.display() } else { format!("{} · {}", g.company, g.display()) };
                    if ui.selectable_label(*value == Some(g.id), t).clicked() {
                        *value = Some(g.id);
                    }
                }
            });
            ui.data_mut(|d| d.insert_temp(id, q));
        });
    }

    // ================================================================ Kasse

    pub fn cash_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("cash").show(ui, |ui| {
            ui.heading("Kasse");
            section(ui, "Kassenbuch und Kassenbericht", true, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Tag");
                    date_button(ui, "cash_day", &mut self.x.cash_day);
                    ui.strong(format!("Kassenstand: {}", euro(self.db.cash_balance(self.x.cash_day).unwrap_or(0))));
                    if self.db.cash_closed(self.x.cash_day).unwrap_or(false) {
                        ui.colored_label(Color32::from_rgb(110, 200, 130), "abgeschlossen");
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Einlage/Entnahme: Text");
                    ui.add(egui::TextEdit::singleline(&mut self.x.cash_text).desired_width(180.0));
                    ui.label("Betrag (− für Entnahme)");
                    ui.add(egui::TextEdit::singleline(&mut self.x.cash_amount).desired_width(80.0));
                    if ui.button("Buchen").clicked() {
                        match parse_euro(&self.x.cash_amount) {
                            None => self.err("Ungültiger Betrag"),
                            Some(c) => {
                                let res = self.db.cash_move(self.x.cash_day, &self.x.cash_text.clone(), c);
                                if self.report(res).is_some() {
                                    self.x.cash_text.clear();
                                    self.x.cash_amount.clear();
                                }
                            }
                        }
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label("Gezählter Bestand");
                    ui.add(egui::TextEdit::singleline(&mut self.x.cash_counted).desired_width(80.0));
                    if ui.button("Kasse abschließen").clicked() {
                        match parse_euro(&self.x.cash_counted) {
                            None => self.err("Bitte gezählten Bestand eingeben"),
                            Some(c) => {
                                let res = self.db.cash_close(self.x.cash_day, c);
                                if let Some(diff) = self.report(res) {
                                    self.ok(&format!("Kasse abgeschlossen, Differenz {}", euro(diff)));
                                }
                            }
                        }
                    }
                    if ui.button("Kassenbericht anzeigen").clicked() {
                        self.invoice_view = self.db.cash_report(self.x.cash_day).ok();
                    }
                });
                for e in self.db.cash_entries(self.x.cash_day).unwrap_or_default() {
                    if e.cents != 0 {
                        ui.label(format!("{}  {}  {}", e.text, euro(e.cents), e.user));
                    }
                }
            });
            section(ui, "Passantenverkauf (ohne Zimmer)", false, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Artikel/Text");
                    ui.add(egui::TextEdit::singleline(&mut self.x.walkin_text).desired_width(160.0));
                    ui.label("Preis");
                    ui.add(egui::TextEdit::singleline(&mut self.x.walkin_amount).desired_width(70.0));
                    for v in [VAT_STANDARD, VAT_FOOD, 0] {
                        ui.selectable_value(&mut self.x.walkin_vat, v, format!("{v} %"));
                    }
                    if ui.button("Hinzufügen").clicked() {
                        match parse_euro(&self.x.walkin_amount) {
                            Some(c) if !self.x.walkin_text.trim().is_empty() => {
                                self.x.walkin_items.push((self.x.walkin_text.trim().to_string(), 1, c, self.x.walkin_vat, String::new()));
                                self.x.walkin_text.clear();
                                self.x.walkin_amount.clear();
                            }
                            _ => self.err("Text und Preis eingeben"),
                        }
                    }
                });
                for a in self.db.articles().unwrap_or_default().into_iter().take(30) {
                    if ui.small_button(format!("{} {}", a.name, euro(a.price_cents))).clicked() {
                        self.x.walkin_items.push((a.name.clone(), 1, a.price_cents, a.vat, String::new()));
                    }
                }
                let sum: i64 = self.x.walkin_items.iter().map(|i| i.1 * i.2).sum();
                for i in &self.x.walkin_items {
                    ui.label(format!("{} × {}  {}  ({} %)", i.1, i.0, euro(i.1 * i.2), i.3));
                }
                ui.horizontal(|ui| {
                    ui.strong(format!("Summe {}", euro(sum)));
                    self.method_combo(ui, "walkin_m");
                    if ui.button("Verkaufen und Beleg").clicked() {
                        let items = std::mem::take(&mut self.x.walkin_items);
                        let m = self.x.walkin_method.clone();
                        let res = self.db.walk_in_sale(&items, "", &m, self.today);
                        if let Some(inv) = self.report(res) {
                            self.ok(&format!("Beleg {} erstellt", inv.number));
                            self.invoice_view = self.db.invoice_text(&inv).ok();
                        } else {
                            self.x.walkin_items = items;
                        }
                    }
                    if ui.button("Leeren").clicked() {
                        self.x.walkin_items.clear();
                    }
                });
            });
            section(ui, "Gutscheine", false, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Wert");
                    ui.add(egui::TextEdit::singleline(&mut self.x.voucher_value).desired_width(70.0));
                    self.method_combo(ui, "voucher_m");
                    if ui.button("Gutschein verkaufen").clicked() {
                        match parse_euro(&self.x.voucher_value) {
                            None => self.err("Ungültiger Wert"),
                            Some(v) => {
                                let m = self.x.walkin_method.clone();
                                let res = self.db.sell_voucher(v, Some(self.today + Duration::days(365 * 3)), "", &m, self.today);
                                if let Some(g) = self.report(res) {
                                    self.ok(&format!("Gutschein {} über {} verkauft (gültig 3 Jahre)", g.code, euro(g.value_cents)));
                                }
                            }
                        }
                    }
                    ui.separator();
                    ui.label("Code");
                    ui.add(egui::TextEdit::singleline(&mut self.x.voucher_code).desired_width(120.0));
                    if ui.button("Prüfen").clicked() {
                        match self.db.voucher(&self.x.voucher_code) {
                            Ok(Some(v)) => self.ok(&format!("{}: Restwert {} ({})", v.code, euro(v.balance_cents), v.status)),
                            _ => self.err("Gutschein nicht gefunden"),
                        }
                    }
                    if ui.button("Stornieren").clicked() {
                        let res = self.db.cancel_voucher(&self.x.voucher_code.clone());
                        if self.report(res).is_some() {
                            self.ok("Gutschein storniert");
                        }
                    }
                });
                ui.small("Einlösen: im Folio einer Reservierung unter „Zahlung“ mit Finanzweg Gutschein und Code.");
                for v in self.db.vouchers().unwrap_or_default().into_iter().take(30) {
                    ui.label(format!("{}  Wert {}  Rest {}  {}  bis {}", v.code, euro(v.value_cents), euro(v.balance_cents), v.status, v.expires.map(date_de).unwrap_or_default()));
                }
            });
            section(ui, "Debitoren (offene Rechnungen)", false, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Zahlungseingang Betrag");
                    ui.add(egui::TextEdit::singleline(&mut self.x.debitor_amount).desired_width(80.0));
                });
                for x in self.db.debitors(true).unwrap_or_default() {
                    let inv = self.db.invoice(x.invoice_id).ok().flatten().unwrap_or_default();
                    ui.horizontal(|ui| {
                        let late = x.due < self.today;
                        let txt = format!("{}  {}  fällig {}  offen {}  Mahnstufe {}", inv.number, inv.recipient.lines().next().unwrap_or(""), date_de(x.due), euro(x.open_cents), x.reminders);
                        if late { ui.colored_label(Color32::from_rgb(235, 100, 100), txt) } else { ui.label(txt) };
                        if ui.small_button("Zahlung").clicked() {
                            let amt = parse_euro(&self.x.debitor_amount).unwrap_or(x.open_cents);
                            let res = self.db.debitor_payment(x.id, amt, self.today);
                            self.report(res);
                        }
                        if ui.small_button("Zahlungserinnerung").clicked() {
                            let res = self.db.remind_debitor(x.id, self.today);
                            if let Some(t) = self.report(res) {
                                self.invoice_view = Some(t);
                            }
                        }
                    });
                }
            });
        });
    }

    pub fn method_combo(&mut self, ui: &mut egui::Ui, salt: &str) {
        let methods = self.db.pay_methods().unwrap_or_default();
        egui::ComboBox::from_id_salt(salt).selected_text(self.x.walkin_method.clone()).show_ui(ui, |ui| {
            for m in methods {
                ui.selectable_value(&mut self.x.walkin_method, m.name.clone(), m.name);
            }
        });
    }

    // ================================================================ Büro

    pub fn office_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("office").show(ui, |ui| {
            ui.heading("Büro");
            let now = Local::now().format("%Y-%m-%d %H:%M").to_string();
            let due = self.db.due_appointments(&now).unwrap_or_default();
            for a in &due {
                ui.horizontal(|ui| {
                    ui.colored_label(Color32::from_rgb(230, 160, 60), format!("Termin fällig: {} {}", a.due, a.text));
                    if ui.small_button("Erledigt").clicked() {
                        let _ = self.db.set_appointment_done(a.id);
                    }
                });
            }
            section(ui, "Marketingaktionen", false, |ui| self.campaigns_section(ui));
            section(ui, "Übergabebuch / Notizblock", true, |ui| {
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::multiline(&mut self.x.note).desired_rows(2).desired_width(420.0));
                    if ui.button("Eintragen").clicked() {
                        let res = self.db.add_note(&self.x.note.clone());
                        if self.report(res).is_some() {
                            self.x.note.clear();
                        }
                    }
                });
                ui.checkbox(&mut self.x.show_archive, "Archiv anzeigen");
                for (id, ts, user, text) in self.db.notes(self.x.show_archive).unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{ts} {user}: {text}"));
                        if !self.x.show_archive && ui.small_button("Archivieren").clicked() {
                            let _ = self.db.archive_note(id);
                        }
                    });
                }
            });
            section(ui, "Nachrichten", false, |ui| {
                ui.horizontal(|ui| {
                    ui.text_edit_singleline(&mut self.x.message);
                    if ui.button("Allgemeine Nachricht").clicked() {
                        let res = self.db.add_message(None, &self.x.message.clone());
                        if self.report(res).is_some() {
                            self.x.message.clear();
                        }
                    }
                });
                for m in self.db.messages(None, true).unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} {} {}", m.created, m.reservation_id.map(|r| format!("Res. {r}:")).unwrap_or_default(), m.text));
                        if ui.small_button("Erledigt").clicked() {
                            let _ = self.db.set_message_done(m.id, true);
                        }
                    });
                }
            });
            section(ui, "Termine", false, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Zeitpunkt (JJJJ-MM-TT HH:MM)");
                    ui.add(egui::TextEdit::singleline(&mut self.x.appt_due).desired_width(130.0));
                    ui.text_edit_singleline(&mut self.x.appt_text);
                    if ui.button("Anlegen").clicked() {
                        let res = self.db.add_appointment(&self.x.appt_due.clone(), &self.x.appt_text.clone());
                        if self.report(res).is_some() {
                            self.x.appt_text.clear();
                        }
                    }
                });
                for a in self.db.appointments(true).unwrap_or_default() {
                    ui.label(format!("{}  {}", a.due, a.text));
                }
            });
            section(ui, "Geburtstage (nächste 10 Tage)", false, |ui| {
                for (g, d) in self.db.birthdays(self.today, 10).unwrap_or_default() {
                    ui.label(format!("{}  {}", date_de(d), g.display()));
                }
            });
            section(ui, "Vorlagen (Korrespondenz)", false, |ui| {
                if ui.button("Standardvorlagen anlegen (falls leer)").clicked() {
                    let res = self.db.ensure_default_templates();
                    self.report(res);
                }
                for t in self.db.templates().unwrap_or_default() {
                    if ui.selectable_label(self.x.tpl.id == t.id, format!("{} [{}]", t.name, t.lang)).clicked() {
                        self.x.tpl = t;
                    }
                }
                ui.horizontal(|ui| {
                    ui.label("Name");
                    ui.text_edit_singleline(&mut self.x.tpl.name);
                    ui.selectable_value(&mut self.x.tpl.lang, "de".to_string(), "Deutsch");
                    ui.selectable_value(&mut self.x.tpl.lang, "en".to_string(), "Englisch");
                });
                ui.horizontal(|ui| {
                    ui.label("Betreff");
                    ui.text_edit_singleline(&mut self.x.tpl.subject);
                });
                ui.add(egui::TextEdit::multiline(&mut self.x.tpl.body).desired_rows(8).desired_width(f32::INFINITY));
                ui.small("Platzhalter: {name} {vorname} {nachname} {firma} {anreise} {abreise} {naechte} {personen} {zimmer} {kategorie} {preis} {gesamt} {nummer} {hotel} {hotel_adresse} {hotel_telefon} {hotel_email} {option_bis}");
                ui.horizontal(|ui| {
                    if ui.button("Vorlage speichern").clicked() {
                        let res = self.db.save_template(&self.x.tpl);
                        if let Some(id) = self.report(res) {
                            self.x.tpl.id = id;
                            self.ok("Vorlage gespeichert");
                        }
                    }
                    if ui.button("Als neue Vorlage").clicked() {
                        self.x.tpl.id = 0;
                    }
                    if self.x.tpl.id != 0 && ui.button("Löschen").clicked() {
                        let _ = self.db.delete_template(self.x.tpl.id);
                        self.x.tpl = Template { lang: "de".into(), ..Default::default() };
                    }
                });
            });
            section(ui, "Mailing / Adressexport", false, |ui| {
                let f = &mut self.x.mailing;
                egui::Grid::new("mailing").num_columns(4).show(ui, |ui| {
                    ui.label("Name/Firma");
                    ui.text_edit_singleline(&mut f.text);
                    ui.label("Land");
                    ui.text_edit_singleline(&mut f.country);
                    ui.end_row();
                    ui.label("PLZ beginnt mit");
                    ui.text_edit_singleline(&mut f.zip_prefix);
                    ui.label("Ort");
                    ui.text_edit_singleline(&mut f.city);
                    ui.end_row();
                    ui.label("Mailingcode");
                    ui.text_edit_singleline(&mut f.mail_code);
                    ui.label("Individualcode");
                    ui.text_edit_singleline(&mut f.ind_code);
                    ui.end_row();
                    ui.label("Marktsegment");
                    ui.text_edit_singleline(&mut f.market_code);
                    ui.label("Herkunft");
                    ui.text_edit_singleline(&mut f.origin_code);
                    ui.end_row();
                    ui.label("Geburtsmonat (1–12)");
                    let mut bm = if f.birthday_month == 0 { String::new() } else { f.birthday_month.to_string() };
                    if ui.text_edit_singleline(&mut bm).changed() {
                        f.birthday_month = bm.trim().parse().unwrap_or(0);
                    }
                    ui.label("Mindestaufenthalte");
                    let mut ms = if f.min_stays == 0 { String::new() } else { f.min_stays.to_string() };
                    if ui.text_edit_singleline(&mut ms).changed() {
                        f.min_stays = ms.trim().parse().unwrap_or(0);
                    }
                    ui.end_row();
                });
                ui.horizontal_wrapped(|ui| {
                    ui.checkbox(&mut f.with_email, "nur mit E-Mail");
                    ui.checkbox(&mut f.consent_only, "nur mit Werbeeinwilligung");
                    ui.checkbox(&mut f.company_only, "nur Firmen");
                });
                ui.horizontal(|ui| {
                    if ui.button("Selektieren").clicked() {
                        let res = self.db.select_guests(&self.x.mailing);
                        if let Some(v) = self.report(res) {
                            self.x.mailing_result = v;
                        }
                    }
                    ui.label(format!("{} Adressen", self.x.mailing_result.len()));
                    if !self.x.mailing_result.is_empty() && ui.button("Als CSV (Excel/Serienbrief)").clicked() {
                        let csv = guests_csv(&self.x.mailing_result);
                        self.save_and_open(&format!("Adressen-{}.csv", self.today), csv.into_bytes());
                    }
                });
                ui.small("Für Werbung nur Adressen mit Einwilligung verwenden (DSGVO).");
            });
            section(ui, "Datenschutz", false, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Adressen ohne Aufenthalt seit");
                    ui.add(egui::TextEdit::singleline(&mut self.x.retention_years).desired_width(30.0));
                    ui.label("Jahren");
                    let years: i64 = self.x.retention_years.trim().parse().unwrap_or(10);
                    let n = self.db.retention_candidates(years, self.today).map(|v| v.len()).unwrap_or(0);
                    ui.label(format!("→ {n} Adressen"));
                    if n > 0 && ui.button("Löschen bzw. anonymisieren").clicked() {
                        let res = self.db.apply_retention(years, self.today);
                        if let Some(k) = self.report(res) {
                            self.ok(&format!("{k} Adressen bereinigt"));
                        }
                    }
                });
                let orphans = self.db.orphan_guests().unwrap_or_default();
                ui.horizontal(|ui| {
                    ui.label(format!("Adressleichen (ohne Reservierung/Korrespondenz): {}", orphans.len()));
                    if !orphans.is_empty() && ui.button("Alle löschen").clicked() {
                        let mut n = 0;
                        for g in &orphans {
                            if self.db.delete_guest(g.id).is_ok() {
                                n += 1;
                            }
                        }
                        self.ok(&format!("{n} Adressen gelöscht"));
                    }
                });
                ui.small("Auskunft und Einwilligungen einzelner Gäste: im Gäste-Fenster.");
            });
        });
    }

    // ================================================================ Stammdaten

    pub fn master_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().id_salt("master").show(ui, |ui| {
            ui.heading("Stammdaten");
            section(ui, "Preiscodes (Preis + Arrangement)", false, |ui| {
                for p in self.db.price_codes().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}  {}  {}{}", p.code, p.name, euro(p.price_cents), if p.breakfast { " inkl. Frühstück" } else { "" }));
                        if ui.small_button("Bearbeiten").clicked() {
                            self.x.pc_price = fmt_input(p.price_cents);
                            self.x.pc = p.clone();
                        }
                        if ui.small_button("Löschen").clicked() {
                            let _ = self.db.delete_price_code(&p.code);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Code");
                    ui.add(egui::TextEdit::singleline(&mut self.x.pc.code).desired_width(60.0));
                    ui.label("Bezeichnung");
                    ui.add(egui::TextEdit::singleline(&mut self.x.pc.name).desired_width(160.0));
                    ui.label("Preis/Nacht");
                    ui.add(egui::TextEdit::singleline(&mut self.x.pc_price).desired_width(70.0));
                    ui.checkbox(&mut self.x.pc.breakfast, "mit Frühstück");
                    if ui.button("Speichern").clicked() {
                        match parse_euro(&self.x.pc_price) {
                            None => self.err("Ungültiger Preis"),
                            Some(c) => {
                                self.x.pc.price_cents = c;
                                let res = self.db.save_price_code(&self.x.pc);
                                if self.report(res).is_some() {
                                    self.x.pc = PriceCode::default();
                                    self.x.pc_price.clear();
                                }
                            }
                        }
                    }
                });
            });
            section(ui, "Artikel und Lager", false, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Lagerkorrektur Menge (+/−)");
                    ui.add(egui::TextEdit::singleline(&mut self.x.stock_delta).desired_width(50.0));
                });
                for a in self.db.articles().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        let low = a.track_stock && a.stock < a.min_stock;
                        let t = format!("{}  {}  [{}]  {}  {} %{}", a.number, a.name, a.department, euro(a.price_cents), a.vat, if a.track_stock { format!("  Bestand {} (min {})", a.stock, a.min_stock) } else { String::new() });
                        if low { ui.colored_label(Color32::from_rgb(230, 160, 60), t) } else { ui.label(t) };
                        if ui.small_button("Bearbeiten").clicked() {
                            self.x.art_price = fmt_input(a.price_cents);
                            self.x.art = a.clone();
                        }
                        if a.track_stock && ui.small_button("Bestand ±").clicked() {
                            let d: i64 = self.x.stock_delta.trim().parse().unwrap_or(0);
                            if d != 0 {
                                let res = self.db.adjust_stock(a.id, d, "Inventur/Zugang");
                                self.report(res);
                            }
                        }
                        if ui.small_button("Löschen").clicked() {
                            let res = self.db.delete_article(a.id);
                            self.report(res);
                        }
                    });
                }
                let all_arts = self.db.articles().unwrap_or_default();
                self.package_editor(ui, &all_arts);
                let deps = self.db.departments().unwrap_or_default();
                ui.horizontal_wrapped(|ui| {
                    ui.label("Nr.");
                    ui.add(egui::TextEdit::singleline(&mut self.x.art.number).desired_width(50.0));
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut self.x.art.name).desired_width(150.0));
                    egui::ComboBox::from_id_salt("art_dep").selected_text(self.x.art.department.clone()).show_ui(ui, |ui| {
                        for d in &deps {
                            ui.selectable_value(&mut self.x.art.department, d.code.clone(), format!("{} {}", d.code, d.name));
                        }
                    });
                    ui.label("Preis");
                    ui.add(egui::TextEdit::singleline(&mut self.x.art_price).desired_width(60.0));
                    for v in [VAT_STANDARD, VAT_FOOD, 0] {
                        ui.selectable_value(&mut self.x.art.vat, v, format!("{v} %"));
                    }
                    ui.checkbox(&mut self.x.art.track_stock, "Lager");
                    if self.x.art.track_stock {
                        ui.label("Bestand");
                        ui.add(egui::DragValue::new(&mut self.x.art.stock));
                        ui.label("Mindestmenge");
                        ui.add(egui::DragValue::new(&mut self.x.art.min_stock));
                    }
                    if ui.button(if self.x.art.id == 0 { "Anlegen" } else { "Speichern" }).clicked() {
                        match parse_euro(&self.x.art_price) {
                            None => self.err("Ungültiger Preis"),
                            Some(c) => {
                                self.x.art.price_cents = c;
                                let res = self.db.save_article(&self.x.art);
                                if self.report(res).is_some() {
                                    self.x.art = Article { vat: VAT_STANDARD, ..Default::default() };
                                    self.x.art_price.clear();
                                }
                            }
                        }
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Abteilungen:");
                    for d in &deps {
                        ui.label(format!("{} {}", d.code, d.name));
                    }
                });
                ui.horizontal(|ui| {
                    ui.label("Neue Abteilung Code");
                    ui.add(egui::TextEdit::singleline(&mut self.x.dep_code).desired_width(50.0));
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut self.x.dep_name).desired_width(120.0));
                    if ui.button("Speichern").clicked() {
                        let res = self.db.save_department(&self.x.dep_code.clone(), &self.x.dep_name.clone());
                        if self.report(res).is_some() {
                            self.x.dep_code.clear();
                            self.x.dep_name.clear();
                        }
                    }
                });
            });
            section(ui, "Finanzwege (Zahlungsarten)", false, |ui| {
                for p in self.db.pay_methods().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}  {}  ({}, {} Kopien)", p.code, p.name, p.kind, p.copies));
                        if ui.small_button("Bearbeiten").clicked() {
                            self.x.pm = p.clone();
                        }
                        if ui.small_button("Löschen").clicked() {
                            let _ = self.db.delete_pay_method(p.id);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.label("Code");
                    ui.add(egui::TextEdit::singleline(&mut self.x.pm.code).desired_width(40.0));
                    ui.label("Name");
                    ui.add(egui::TextEdit::singleline(&mut self.x.pm.name).desired_width(140.0));
                    for (k, l) in [("cash", "Bar"), ("card", "Karte"), ("transfer", "Überweisung"), ("voucher", "Gutschein"), ("debitor", "Debitor")] {
                        ui.selectable_value(&mut self.x.pm.kind, k.to_string(), l);
                    }
                    ui.label("Kopien");
                    ui.add(egui::DragValue::new(&mut self.x.pm.copies).range(0..=5));
                    if ui.button("Speichern").clicked() {
                        let res = self.db.save_pay_method(&self.x.pm);
                        if self.report(res).is_some() {
                            self.x.pm = PayMethod { copies: 1, kind: "cash".into(), ..Default::default() };
                        }
                    }
                });
            });
            section(ui, "Marktsegmente und Herkunftscodes", false, |ui| {
                let (mut rm, mut ro) = self.db.codes_required().unwrap_or((false, false));
                ui.horizontal(|ui| {
                    let a = ui.checkbox(&mut rm, "Marktsegment ist Pflicht").changed();
                    let b = ui.checkbox(&mut ro, "Herkunft ist Pflicht").changed();
                    if a || b {
                        let _ = self.db.set_codes_required(rm, ro);
                    }
                });
                ui.columns(2, |c| {
                    c[0].strong("Marktsegmente");
                    for m in self.db.market_codes().unwrap_or_default() {
                        c[0].horizontal(|ui| {
                            ui.label(format!("{} {}", m.code, m.name));
                            if ui.small_button("×").clicked() {
                                let _ = self.db.delete_market_code(&m.code);
                            }
                        });
                    }
                    c[0].horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.x.mc.code).desired_width(40.0).hint_text("Code"));
                        ui.add(egui::TextEdit::singleline(&mut self.x.mc.name).desired_width(120.0).hint_text("Name"));
                        if ui.button("+").clicked() {
                            let res = self.db.save_market_code(&self.x.mc);
                            if self.report(res).is_some() {
                                self.x.mc = Code::default();
                            }
                        }
                    });
                    c[1].strong("Herkunft (mit Provision)");
                    for o in self.db.origin_codes().unwrap_or_default() {
                        c[1].horizontal(|ui| {
                            ui.label(format!("{} {} ({} %)", o.code, o.name, o.commission_pct));
                            if ui.small_button("×").clicked() {
                                let _ = self.db.delete_origin_code(&o.code);
                            }
                        });
                    }
                    c[1].horizontal(|ui| {
                        ui.add(egui::TextEdit::singleline(&mut self.x.oc.code).desired_width(40.0).hint_text("Code"));
                        ui.add(egui::TextEdit::singleline(&mut self.x.oc.name).desired_width(100.0).hint_text("Name"));
                        ui.add(egui::TextEdit::singleline(&mut self.x.oc_pct).desired_width(40.0).hint_text("%"));
                        if ui.button("+").clicked() {
                            self.x.oc.commission_pct = self.x.oc_pct.replace(',', ".").trim().parse().unwrap_or(0.0);
                            let res = self.db.save_origin_code(&self.x.oc);
                            if self.report(res).is_some() {
                                self.x.oc = OriginCode::default();
                                self.x.oc_pct = "0".into();
                            }
                        }
                    });
                });
            });
            section(ui, "Kontingente", false, |ui| {
                for a in self.db.allotments().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!(
                            "{}  {}  {} – {}  {} Zimmer  Freigabe {}",
                            a.name,
                            self.cat_name(a.category_id),
                            date_de(a.from),
                            date_de(a.to),
                            a.rooms,
                            a.release.map(date_de).unwrap_or_else(|| "–".into())
                        ));
                        if ui.small_button("Löschen").clicked() {
                            let res = self.db.delete_allotment(a.id);
                            self.report(res);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.x.allot_name).desired_width(120.0).hint_text("Name"));
                    egui::ComboBox::from_id_salt("allot_cat").selected_text(self.cat_name(self.x.allot_cat)).show_ui(ui, |ui| {
                        for c in &self.cats {
                            ui.selectable_value(&mut self.x.allot_cat, c.id, &c.name);
                        }
                    });
                    date_button(ui, "al_from", &mut self.x.allot_from);
                    date_button(ui, "al_to", &mut self.x.allot_to);
                    ui.add(egui::TextEdit::singleline(&mut self.x.allot_rooms).desired_width(30.0).hint_text("Zi."));
                    ui.add(egui::TextEdit::singleline(&mut self.x.allot_release).desired_width(90.0).hint_text("Freigabe TT.MM.JJJJ"));
                    if ui.button("Anlegen").clicked() {
                        let a = Allotment {
                            id: 0,
                            name: self.x.allot_name.clone(),
                            category_id: self.x.allot_cat,
                            from: self.x.allot_from,
                            to: self.x.allot_to,
                            rooms: self.x.allot_rooms.trim().parse().unwrap_or(0),
                            release: NaiveDate::parse_from_str(self.x.allot_release.trim(), "%d.%m.%Y").ok(),
                        };
                        let res = self.db.save_allotment(&a);
                        if self.report(res).is_some() {
                            self.x.allot_name.clear();
                        }
                    }
                });
            });
            section(ui, "Verbindungszimmer", false, |ui| {
                for (a, b, k) in self.db.room_links().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} ↔ {} ({k})", self.room_no(Some(a)), self.room_no(Some(b))));
                        if ui.small_button("Trennen").clicked() {
                            let _ = self.db.unlink_rooms(a, b);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    for (salt, v) in [("link_a", 0), ("link_b", 1)] {
                        let cur = if v == 0 { self.x.link_a } else { self.x.link_b };
                        let mut sel = cur;
                        egui::ComboBox::from_id_salt(salt).selected_text(self.room_no(Some(cur))).show_ui(ui, |ui| {
                            for r in &self.rooms {
                                ui.selectable_value(&mut sel, r.id, &r.number);
                            }
                        });
                        if v == 0 { self.x.link_a = sel } else { self.x.link_b = sel }
                    }
                    if ui.button("Verbinden").clicked() {
                        let res = self.db.link_rooms(self.x.link_a, self.x.link_b, "connecting");
                        self.report(res);
                    }
                });
            });
            section(ui, "Währungen", false, |ui| {
                for c in self.db.currencies().unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} {}  1 {} = {} €", c.code, c.name, c.code, c.rate));
                        if c.code != "EUR" && ui.small_button("×").clicked() {
                            let _ = self.db.delete_currency(&c.code);
                        }
                    });
                }
                ui.horizontal(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.x.cur.code).desired_width(40.0).hint_text("ISO"));
                    ui.add(egui::TextEdit::singleline(&mut self.x.cur.name).desired_width(100.0).hint_text("Name"));
                    ui.add(egui::TextEdit::singleline(&mut self.x.cur_rate).desired_width(70.0).hint_text("Kurs in €"));
                    if ui.button("Speichern").clicked() {
                        self.x.cur.rate = self.x.cur_rate.replace(',', ".").trim().parse().unwrap_or(0.0);
                        let res = self.db.save_currency(&self.x.cur);
                        if self.report(res).is_some() {
                            self.x.cur = Currency { code: String::new(), name: String::new(), rate: 1.0 };
                            self.x.cur_rate.clear();
                        }
                    }
                });
            });
            section(ui, "Beherbergungsabgabe (Prozent vom Logis)", false, |ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Aktuell: {}", self.db.lodging_tax_pct().ok().flatten().map(|p| format!("{p} %")).unwrap_or_else(|| "keine".into())));
                    ui.add(egui::TextEdit::singleline(&mut self.x.tax_pct).desired_width(50.0).hint_text("%"));
                    if ui.button("Setzen").clicked() {
                        let p: f64 = self.x.tax_pct.replace(',', ".").trim().parse().unwrap_or(0.0);
                        let res = self.db.set_lodging_tax_pct(p);
                        self.report(res);
                    }
                });
                ui.small("Für Städte mit Kultur-/Beherbergungsabgabe in Prozent. Pauschale Kurtaxe pro Person: Einstellungen.");
            });
            section(ui, "Tagungsräume und Veranstaltungen", false, |ui| self.events_section(ui));
            section(ui, "Benutzer und Rechte", false, |ui| self.users_section(ui));
            section(ui, "E-Mail-Versand (SMTP)", false, |ui| self.smtp_section(ui));
            section(ui, "Dokumente, Farben, Arbeitsplatz", false, |ui| self.prefs_section(ui));
            section(ui, "Eigentümer", false, |ui| self.owners_section(ui));
            section(ui, "Handy-Ansicht (Housekeeping im WLAN)", false, |ui| self.mobile_section(ui));
        });
    }

    fn events_section(&mut self, ui: &mut egui::Ui) {
        let rooms = self.db.meeting_rooms().unwrap_or_default();
        for m in &rooms {
            let parent = m.parent_id.and_then(|p| rooms.iter().find(|r| r.id == p)).map(|r| format!(" (Teil von {})", r.name)).unwrap_or_default();
            ui.label(format!("{}{}  {} Pers.  {}", m.name, parent, m.capacity, euro(m.price_cents)));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.x.mr.name).desired_width(120.0).hint_text("Raumname"));
            ui.label("Personen");
            ui.add(egui::DragValue::new(&mut self.x.mr.capacity));
            ui.add(egui::TextEdit::singleline(&mut self.x.mr_price).desired_width(70.0).hint_text("Miete"));
            let parent_name = self.x.mr.parent_id.and_then(|p| rooms.iter().find(|r| r.id == p)).map(|r| r.name.clone()).unwrap_or_else(|| "kein Teilraum".into());
            egui::ComboBox::from_id_salt("mr_parent").selected_text(parent_name).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.x.mr.parent_id, None, "kein Teilraum");
                for r in &rooms {
                    ui.selectable_value(&mut self.x.mr.parent_id, Some(r.id), format!("Teil von {}", r.name));
                }
            });
            if ui.button("Raum anlegen").clicked() {
                self.x.mr.price_cents = parse_euro(&self.x.mr_price).unwrap_or(0);
                let res = self.db.save_meeting_room(&self.x.mr);
                if self.report(res).is_some() {
                    self.x.mr = MeetingRoom::default();
                    self.x.mr_price.clear();
                }
            }
        });
        if rooms.is_empty() {
            return;
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.strong("Tagesplan");
            date_button(ui, "ev_day", &mut self.x.ev_day);
        });
        let evs = self.db.events(self.x.ev_day, self.x.ev_day + Duration::days(7)).unwrap_or_default();
        for e in &evs {
            let room = rooms.iter().find(|r| r.id == e.room_id).map(|r| r.name.clone()).unwrap_or_default();
            ui.label(format!("{} {}–{}  {}  {}  {} Pers.  {}", date_de(e.date), e.from_time, e.to_time, room, e.title, e.persons, e.status));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.x.ev.title).desired_width(140.0).hint_text("Titel"));
            let rname = rooms.iter().find(|r| r.id == self.x.ev.room_id).map(|r| r.name.clone()).unwrap_or_else(|| "Raum wählen".into());
            egui::ComboBox::from_id_salt("ev_room").selected_text(rname).show_ui(ui, |ui| {
                for r in &rooms {
                    ui.selectable_value(&mut self.x.ev.room_id, r.id, &r.name);
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.x.ev.from_time).desired_width(45.0));
            ui.label("–");
            ui.add(egui::TextEdit::singleline(&mut self.x.ev.to_time).desired_width(45.0));
            ui.label("Pers.");
            ui.add(egui::DragValue::new(&mut self.x.ev.persons));
            ui.add(egui::TextEdit::singleline(&mut self.x.ev_price).desired_width(60.0).hint_text("Preis"));
            if ui.button("Veranstaltung anlegen").clicked() {
                self.x.ev.date = self.x.ev_day;
                self.x.ev.price_cents = parse_euro(&self.x.ev_price).unwrap_or(0);
                let res = self.db.save_event(&self.x.ev);
                if self.report(res).is_some() {
                    self.x.ev.title.clear();
                    self.ok("Veranstaltung angelegt");
                }
            }
        });
    }

    fn users_section(&mut self, ui: &mut egui::Ui) {
        ui.small("Ohne Benutzer startet HoKesteral ohne Anmeldung (Einzelplatz). Sobald ein Supervisor angelegt ist, ist die Anmeldung Pflicht.");
        for u in self.db.users().unwrap_or_default() {
            ui.label(format!("{}  {}  {}  {}", u.login, u.name, u.role.label(), if u.active { "aktiv" } else { "gesperrt" }));
        }
        ui.horizontal_wrapped(|ui| {
            ui.add(egui::TextEdit::singleline(&mut self.x.user_login).desired_width(90.0).hint_text("Anmeldename"));
            ui.add(egui::TextEdit::singleline(&mut self.x.user_name).desired_width(120.0).hint_text("Name"));
            egui::ComboBox::from_id_salt("user_role").selected_text(ROLES[self.x.user_role].label()).show_ui(ui, |ui| {
                for (i, r) in ROLES.iter().enumerate() {
                    ui.selectable_value(&mut self.x.user_role, i, r.label());
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.x.user_pw).password(true).desired_width(110.0).hint_text("Passwort (min. 8)"));
            if ui.button("Benutzer anlegen").clicked() {
                let res = self.db.add_user(&self.x.user_login.clone(), &self.x.user_name.clone(), ROLES[self.x.user_role], &self.x.user_pw.clone());
                if self.report(res).is_some() {
                    self.ok("Benutzer angelegt");
                    self.x.user_login.clear();
                    self.x.user_name.clear();
                    self.x.user_pw.clear();
                }
            }
        });
    }
}
