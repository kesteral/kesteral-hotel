//! Detailpanel einer Reservierung sowie die Formulare für Reservierung und Gast.

use crate::paths::{fmt_input, parse_euro};
use crate::{date_button, status_color, App};
use chrono::{Duration, NaiveDate};
use eframe::egui;
use hokesteral_core::*;

pub(crate) struct GuestForm {
    pub g: Guest,
    pub merge_with: i64,
    pub for_res: bool,
    pub confirm_delete: bool,
}
impl GuestForm {
    pub fn new(g: Guest) -> Self {
        GuestForm { g, merge_with: 0, for_res: false, confirm_delete: false }
    }
}

pub(crate) struct ResForm {
    pub id: Option<i64>,
    pub guest_id: i64,
    pub guest_search: String,
    pub room_id: Option<i64>,
    pub category_id: i64,
    pub arrival: NaiveDate,
    pub departure: NaiveDate,
    pub adults: i64,
    pub status: Status,
    pub breakfast: bool,
    pub tax_exempt: bool,
    pub rate: String,
    pub rate_touched: bool,
    pub note: String,
    pub companions: String,
    pub arrival_locked: bool,
    pub ext: NewReservation,
    pub option_text: String,
}

impl App {
    pub fn open_new_res(&mut self, room: Option<i64>, arrival: NaiveDate) {
        if self.needs_setup() {
            return;
        }
        let category_id = room
            .and_then(|r| self.rooms.iter().find(|x| x.id == r))
            .map(|r| r.category_id)
            .or(self.cats.first().map(|c| c.id))
            .unwrap_or(0);
        let price = self.cats.iter().find(|c| c.id == category_id).map(|c| c.price_cents).unwrap_or(0);
        self.res_form = Some(ResForm {
            id: None,
            guest_id: 0,
            guest_search: String::new(),
            room_id: room,
            category_id,
            arrival,
            departure: arrival + Duration::days(1),
            adults: 2,
            status: Status::Definite,
            breakfast: false,
            tax_exempt: false,
            rate: fmt_input(price),
            rate_touched: false,
            note: String::new(),
            companions: String::new(),
            arrival_locked: false,
            ext: NewReservation::default(),
            option_text: String::new(),
        });
    }

    pub fn open_edit_res(&mut self, r: &Reservation) {
        self.res_form = Some(ResForm {
            id: Some(r.id),
            guest_id: r.guest_id,
            guest_search: String::new(),
            room_id: r.room_id,
            category_id: r.category_id,
            arrival: r.arrival,
            departure: r.departure,
            adults: r.adults,
            status: r.status,
            breakfast: r.breakfast,
            tax_exempt: r.tax_exempt,
            rate: fmt_input(r.rate_cents),
            rate_touched: true,
            note: r.note.clone(),
            companions: r.companions.clone(),
            arrival_locked: r.status == Status::CheckedIn,
            ext: NewReservation::from(r),
            option_text: r.option_until.map(date_de).unwrap_or_default(),
        });
    }

    fn invoice_pdf_for(&mut self, inv: &Invoice) {
        let Some(rid) = inv.reservation_id else { return self.err("Rechnung ohne Reservierung: PDF folgt im Rechnungsarchiv") };
        let Some(r) = self.report(self.db.reservation(rid)).flatten() else { return };
        let g = self.db.guest(r.guest_id).ok().flatten().unwrap_or_default();
        let lines = self.report(self.db.invoice_lines(inv.id)).unwrap_or_default();
        let orig = inv.credit_for.and_then(|id| self.db.invoice(id).ok().flatten()).map(|i| i.number);
        let room = self.room_no(r.room_id);
        let bytes = pdf::invoice_pdf(&self.hotel, &g, &r, &room, inv, orig.as_deref(), &lines);
        self.save_and_open(&format!("{}.pdf", inv.number), bytes);
    }

    pub fn detail_panel(&mut self, ui: &mut egui::Ui) {
        let Some(id) = self.selected else { return };
        let Some(r) = self.db.reservation(id).ok().flatten() else {
            self.selected = None;
            return;
        };
        let g = self.db.guest(r.guest_id).ok().flatten().unwrap_or_default();
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.heading(format!("Reservierung {}", r.id));
                if ui.button("Schließen").clicked() {
                    self.selected = None;
                }
            });
            if ui.link(egui::RichText::new(g.display()).strong()).on_hover_text("Gast öffnen").clicked() {
                self.edit_guest = Some(GuestForm::new(g.clone()));
            }
            ui.horizontal(|ui| {
                let id = ui.make_persistent_id(("qe", g.id));
                let mut name: String = ui.data_mut(|d| d.get_temp::<String>(id)).unwrap_or_else(|| g.last_name.clone());
                ui.add(egui::TextEdit::singleline(&mut name).desired_width(140.0)).on_hover_text("Nachname schnell ändern");
                if name != g.last_name && ui.small_button("Name speichern").clicked() {
                    let mut g2 = g.clone();
                    g2.last_name = name.clone();
                    let res = self.db.save_guest(&g2);
                    self.report(res);
                }
                ui.data_mut(|d| d.insert_temp(id, name));
            });
            if !g.company.is_empty() {
                ui.label(&g.company);
            }
            if !g.city.is_empty() {
                ui.label(format!("{} {}", g.zip, g.city));
            }
            ui.colored_label(status_color(r.status), r.status.label());
            ui.label(format!(
                "{} – {} ({} Nächte, {} Pers.) · {} · {}",
                r.arrival.format("%d.%m."),
                date_de(r.departure),
                r.nights(),
                r.adults,
                self.cat_name(r.category_id),
                if r.breakfast { "mit Frühstück" } else { "ohne Frühstück" }
            ));
            ui.label(format!("Zimmer {} · {} pro Nacht{}", self.room_no(r.room_id), euro(r.rate_cents), if r.tax_exempt { " · kurtaxfrei" } else { "" }));
            if !r.note.is_empty() {
                ui.label(format!("Notiz: {}", r.note));
            }
            if r.room_id.is_none() && matches!(r.status, Status::Option | Status::Definite) {
                ui.colored_label(egui::Color32::from_rgb(230, 160, 60), "Noch kein Zimmer zugewiesen");
                let mut chosen = None;
                egui::ComboBox::from_id_salt("room_assign").selected_text("Zimmer wählen").show_ui(ui, |ui| {
                    for room in self.rooms.iter().filter(|x| x.category_id == r.category_id) {
                        let free = self.db.room_free(room.id, r.arrival, r.departure, Some(r.id)).unwrap_or(false);
                        ui.add_enabled_ui(free, |ui| {
                            if ui.selectable_label(false, if free { room.number.clone() } else { format!("{} (belegt)", room.number) }).clicked() {
                                chosen = Some(room.id);
                            }
                        });
                    }
                });
                if let Some(room) = chosen {
                    let res = self.db.assign_room(r.id, room);
                    if self.report(res).is_some() {
                        self.ok("Zimmer zugewiesen");
                    }
                }
            }
            ui.separator();
            ui.horizontal_wrapped(|ui| self.actions(ui, &r, &g));

            self.folio_section(ui, &r);
        });
    }

    fn actions(&mut self, ui: &mut egui::Ui, r: &Reservation, g: &Guest) {
        let open = r.status.is_open();
        if open {
            if ui.button("Einchecken").clicked() {
                let res = self.db.check_in(r.id, self.today);
                if self.report(res).is_some() {
                    self.ok("Eingecheckt. Die erste Nacht ist gebucht");
                    self.reload();
                    if g.needs_registration_form() {
                        self.ok("Eingecheckt. Für diesen ausländischen Gast bitte den Meldeschein drucken");
                    }
                }
            }
            if r.arrival <= self.today && ui.button("No-Show").on_hover_text("Gast nicht angereist: Zimmer wird frei. Gebühr = Betrag im Zahlungsfeld").clicked() {
                let fee = parse_euro(&self.payment_input).unwrap_or(0).max(0);
                let res = self.db.mark_no_show(r.id, fee, self.today);
                if self.report(res).is_some() {
                    self.ok("Als nicht angereist markiert");
                }
            }
            if matches!(r.status, Status::Option | Status::Tentative) && ui.button("Definitiv setzen").clicked() {
                let res = self.db.set_status(r.id, Status::Definite);
                self.report(res);
            }
        }
        if (open || r.status == Status::CheckedIn) && ui.button("Bearbeiten").clicked() {
            self.open_edit_res(r);
        }
        if r.status == Status::CheckedIn {
            if ui.button("Rechnungen erstellen").on_hover_text("je Rechnungsfenster mit offenen Positionen").clicked() {
                let res = self.db.close_all_invoices(r.id, self.today);
                if let Some(invs) = self.report(res) {
                    self.ok(&format!("{} Rechnung(en) erstellt", invs.len()));
                    for inv in invs {
                        self.invoice_pdf_for(&inv);
                    }
                }
            }
            if ui.button("Auschecken").clicked() {
                let res = self.db.check_out(r.id, self.today);
                if self.report(res).is_some() {
                    self.ok("Ausgecheckt. Das Zimmer ist auf schmutzig gesetzt");
                    self.reload();
                }
            }
        }
        if r.status == Status::CheckedOut && ui.button("Rechnung erstellen").on_hover_text("falls noch Positionen offen sind").clicked() {
            let res = self.db.close_all_invoices(r.id, self.today);
            if let Some(invs) = self.report(res) {
                for inv in invs {
                    self.invoice_pdf_for(&inv);
                }
            }
        }
        if r.status != Status::Cancelled {
            if ui.button("Bestätigung (PDF)").clicked() {
                let cat = self.cat_name(r.category_id);
                let room = self.rooms.iter().find(|x| Some(x.id) == r.room_id).map(|x| x.number.clone());
                let bytes = pdf::confirmation_pdf(&self.hotel, g, r, &cat, room.as_deref(), self.today);
                self.save_and_open(&format!("Bestaetigung-{}.pdf", r.id), bytes);
            }
            let label = if g.needs_registration_form() { "Meldeschein (PDF) *" } else { "Meldeschein (PDF)" };
            if ui.button("Meldeschein digital").on_hover_text("Gast unterschreibt am Bildschirm/Tablet").clicked() {
                self.x.sign = Some((r.id, vec![]));
            }
            if ui.button(label).on_hover_text("Pflicht nur für ausländische Gäste (§ 29 BMG)").clicked() {
                let bytes = pdf::registration_pdf(&self.hotel, g, r);
                self.save_and_open(&format!("Meldeschein-{}.pdf", r.id), bytes);
            }
        }
        let may_cancel = self.user.as_ref().map(|u| u.role.can(Perm::CancelReservation)).unwrap_or(true);
        if open && may_cancel && ui.button("Stornieren").clicked() {
            let res = self.db.cancel_reservation(r.id);
            if self.report(res).is_some() {
                self.ok("Reservierung storniert");
                self.selected = None;
            }
        }
    }

    pub fn res_form_window(&mut self, ctx: &egui::Context) {
        let Some(mut n) = self.res_form.take() else { return };
        let mut open = true;
        let mut save = false;
        let mut cancel = false;
        let guests = self.db.guests(&n.guest_search).unwrap_or_default();
        let title = if n.id.is_some() { "Reservierung bearbeiten" } else { "Neue Reservierung" };
        egui::Window::new(title).open(&mut open).collapsible(false).default_width(480.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Gast suchen:");
                ui.add(egui::TextEdit::singleline(&mut n.guest_search).desired_width(160.0));
                if ui.small_button("+ Neuer Gast").clicked() {
                    let mut f = GuestForm::new(Guest { country: "DE".into(), nationality: "DE".into(), ..Default::default() });
                    f.for_res = true;
                    self.edit_guest = Some(f);
                }
            });
            egui::ComboBox::from_id_salt("nr_guest")
                .width(320.0)
                .selected_text(if n.guest_id == 0 { "– Gast wählen –".to_string() } else { self.guest_name(n.guest_id) })
                .show_ui(ui, |ui| {
                    for g in guests.iter().take(60) {
                        let label = if g.city.is_empty() { g.display() } else { format!("{} ({})", g.display(), g.city) };
                        if ui.selectable_label(n.guest_id == g.id, label).clicked() {
                            n.guest_id = g.id;
                        }
                    }
                });
            ui.horizontal(|ui| {
                ui.label("Anreise");
                ui.add_enabled_ui(!n.arrival_locked, |ui| {
                    date_button(ui, "nr_arr", &mut n.arrival);
                });
                ui.label("Abreise");
                date_button(ui, "nr_dep", &mut n.departure);
            });
            if n.departure <= n.arrival {
                n.departure = n.arrival + Duration::days(1);
            }
            ui.horizontal(|ui| {
                ui.label("Kategorie");
                egui::ComboBox::from_id_salt("nr_cat").selected_text(self.cat_name(n.category_id)).show_ui(ui, |ui| {
                    for c in &self.cats {
                        if ui.selectable_label(n.category_id == c.id, &c.name).clicked() {
                            n.category_id = c.id;
                            if !n.rate_touched {
                                n.rate = fmt_input(c.price_cents);
                            }
                            if n.room_id.and_then(|r| self.rooms.iter().find(|x| x.id == r)).map(|r| r.category_id) != Some(c.id) {
                                n.room_id = None;
                            }
                        }
                    }
                });
                ui.label("Zimmer");
                egui::ComboBox::from_id_salt("nr_room").selected_text(self.room_no(n.room_id)).show_ui(ui, |ui| {
                    ui.selectable_value(&mut n.room_id, None, "– offen –");
                    for r in self.rooms.iter().filter(|r| r.category_id == n.category_id) {
                        let free = self.db.room_free(r.id, n.arrival, n.departure, n.id).unwrap_or(false);
                        let label = if free { r.number.clone() } else { format!("{} (belegt)", r.number) };
                        ui.add_enabled_ui(free, |ui| {
                            ui.selectable_value(&mut n.room_id, Some(r.id), label);
                        });
                    }
                });
            });
            let free = self.db.free_in_category(n.category_id, n.arrival, n.departure, n.id).unwrap_or(0);
            ui.small(format!("Frei in der Kategorie im Zeitraum: {free}"));
            ui.horizontal(|ui| {
                ui.label("Personen");
                ui.add(egui::DragValue::new(&mut n.adults).range(1..=12));
                ui.label("Preis/Nacht €");
                if ui.add(egui::TextEdit::singleline(&mut n.rate).desired_width(70.0)).changed() {
                    n.rate_touched = true;
                }
                ui.checkbox(&mut n.breakfast, "Frühstück");
                if self.hotel.city_tax_cents > 0 {
                    ui.checkbox(&mut n.tax_exempt, "kurtaxfrei");
                }
            });
            if n.id.is_none() {
                ui.horizontal(|ui| {
                    ui.label("Status");
                    egui::ComboBox::from_id_salt("nr_st").selected_text(n.status.label()).show_ui(ui, |ui| {
                        ui.selectable_value(&mut n.status, Status::Definite, "Definitiv");
                        ui.selectable_value(&mut n.status, Status::Option, "Option");
                        ui.selectable_value(&mut n.status, Status::Tentative, "Tentativ");
                    });
                });
            }
            let nights = (n.departure - n.arrival).num_days();
            if let Some(rate) = parse_euro(&n.rate) {
                let mut est = rate * nights;
                if n.breakfast {
                    est += self.hotel.breakfast_cents * n.adults * nights;
                }
                if self.hotel.city_tax_cents > 0 && !n.tax_exempt {
                    est += self.hotel.city_tax_cents * n.adults * nights;
                }
                ui.small(format!("{nights} Nächte, voraussichtlich {}", euro(est)));
            }
            ui.label("Notiz");
            ui.add(egui::TextEdit::singleline(&mut n.note).desired_width(f32::INFINITY));
            self.res_form_extra(ui, &mut n);
            ui.label("Mitreisende (je Zeile: Name, Staatsangehörigkeit)");
            ui.add(egui::TextEdit::multiline(&mut n.companions).desired_rows(2).desired_width(f32::INFINITY));
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.add_enabled(n.guest_id != 0, egui::Button::new(if n.id.is_some() { "Speichern" } else { "Anlegen" })).clicked() {
                    save = true;
                }
                if ui.button("Abbrechen").clicked() {
                    cancel = true;
                }
            });
        });
        if save {
            match parse_euro(&n.rate) {
                None => self.err("Ungültiger Preis"),
                Some(rate) => {
                    let mut base = n.ext.clone();
                    base.option_until = NaiveDate::parse_from_str(n.option_text.trim(), "%d.%m.%Y").ok();
                    let new = NewReservation {
                        guest_id: n.guest_id,
                        room_id: n.room_id,
                        category_id: n.category_id,
                        arrival: n.arrival,
                        departure: n.departure,
                        adults: n.adults,
                        status: n.status,
                        rate_cents: rate,
                        breakfast: n.breakfast,
                        note: n.note.clone(),
                        companions: n.companions.clone(),
                        tax_exempt: n.tax_exempt,
                        ..base
                    };
                    let res = match n.id {
                        Some(id) => self.db.update_reservation(id, &new, self.today).map(|_| id),
                        None => self.db.create_reservation(&new),
                    };
                    if let Some(id) = self.report(res) {
                        self.selected = Some(id);
                        self.ok(if n.id.is_some() { "Reservierung geändert" } else { "Reservierung angelegt" });
                        return;
                    }
                }
            }
        }
        if open && !cancel {
            self.res_form = Some(n);
        }
    }

    pub fn guest_window(&mut self, ctx: &egui::Context) {
        let Some(mut f) = self.edit_guest.take() else { return };
        let mut open = true;
        let mut save = false;
        let mut delete = false;
        let mut merge = false;
        let mut new_res = false;
        let stays = if f.g.id != 0 { self.db.guest_stays(f.g.id).unwrap_or_default() } else { vec![] };
        let others: Vec<Guest> = if f.g.id != 0 { self.db.guests(&f.g.last_name).unwrap_or_default().into_iter().filter(|x| x.id != f.g.id).collect() } else { vec![] };
        egui::Window::new(if f.g.id == 0 { "Neuer Gast" } else { "Gast" }).open(&mut open).collapsible(false).default_width(460.0).show(ctx, |ui| {
            egui::Grid::new("gform").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                let g = &mut f.g;
                for (label, field) in [
                    ("Nachname *", &mut g.last_name),
                    ("Vorname", &mut g.first_name),
                    ("Firma", &mut g.company),
                    ("E-Mail", &mut g.email),
                    ("Telefon", &mut g.phone),
                    ("Straße", &mut g.street),
                    ("PLZ", &mut g.zip),
                    ("Ort", &mut g.city),
                    ("Land", &mut g.country),
                    ("Staatsangehörigkeit", &mut g.nationality),
                    ("Geburtsdatum", &mut g.birthdate),
                    ("Ausweis-/Pass-Nr.", &mut g.id_number),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(field).desired_width(260.0));
                    ui.end_row();
                }
                ui.label("Notizen");
                ui.add(egui::TextEdit::multiline(&mut g.notes).desired_rows(2).desired_width(260.0));
                ui.end_row();
            });
            self.guest_crm(ui, &mut f.g);
            if f.g.needs_registration_form() {
                ui.small("Ausländischer Gast: Meldeschein erforderlich. Bitte Geburtsdatum und Ausweisnummer erfassen.");
            }
            ui.horizontal(|ui| {
                if ui.button("Speichern").clicked() {
                    save = true;
                }
                if f.g.id != 0 && ui.button("Neue Reservierung").clicked() {
                    new_res = true;
                }
            });
            if f.g.id != 0 {
                ui.separator();
                ui.strong(format!("Aufenthalte ({})", stays.len()));
                for r in stays.iter().take(8) {
                    ui.label(format!("{} – {} · {} · {}", date_de(r.arrival), date_de(r.departure), self.room_no(r.room_id), r.status.label()));
                }
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label("Dublette zusammenführen:");
                    egui::ComboBox::from_id_salt("merge").width(200.0).selected_text(if f.merge_with == 0 { "– Gast wählen –".to_string() } else { self.guest_name(f.merge_with) }).show_ui(ui, |ui| {
                        for o in others.iter().take(40) {
                            ui.selectable_value(&mut f.merge_with, o.id, o.display());
                        }
                    });
                    if ui.add_enabled(f.merge_with != 0, egui::Button::new("Zusammenführen")).on_hover_text("Alle Aufenthalte des gewählten Gastes wandern zu diesem Gast, der gewählte wird gelöscht").clicked() {
                        merge = true;
                    }
                });
                if stays.is_empty() {
                    ui.checkbox(&mut f.confirm_delete, "Gast löschen bestätigen");
                    if ui.add_enabled(f.confirm_delete, egui::Button::new("Löschen")).clicked() {
                        delete = true;
                    }
                }
            }
        });
        let mut keep = open;
        if save {
            let res = self.db.save_guest(&f.g);
            if let Some(id) = self.report(res) {
                self.ok("Gast gespeichert");
                if f.for_res {
                    if let Some(rf) = &mut self.res_form {
                        rf.guest_id = id;
                    }
                }
                f.g.id = id;
                keep = f.for_res.then_some(false).unwrap_or(true);
            }
        }
        if merge {
            let into = f.g.id;
            let from = f.merge_with;
            let res = self.db.merge_guests(into, from);
            if self.report(res).is_some() {
                self.ok("Gäste zusammengeführt");
                f.merge_with = 0;
            }
        }
        if delete {
            let res = self.db.delete_guest(f.g.id);
            if self.report(res).is_some() {
                self.ok("Gast gelöscht");
                keep = false;
            }
        }
        if new_res {
            self.open_new_res(None, self.today);
            if let Some(rf) = &mut self.res_form {
                rf.guest_id = f.g.id;
            }
            keep = false;
        }
        if keep {
            self.edit_guest = Some(f);
        }
    }
}

impl App {
    /// CRM-Felder, Datenschutz und Verknüpfungen im Gäste-Fenster.
    fn guest_crm(&mut self, ui: &mut egui::Ui, g: &mut Guest) {
        ui.horizontal(|ui| {
            if ui.small_button("Ort/Bundesland aus PLZ").clicked() {
                match self.db.lookup_zip(&g.zip, &g.country) {
                    Ok(Some((city, state, pre))) => {
                        if !city.is_empty() {
                            g.city = city;
                        }
                        let mut info = state;
                        if !pre.is_empty() {
                            info += &format!(", Vorwahl {pre}");
                            if g.phone.is_empty() {
                                g.phone = format!("{pre} ");
                            }
                        }
                        self.ok(&format!("PLZ erkannt: {info}"));
                    }
                    _ => self.err("PLZ unbekannt. Der Ort wird beim Speichern gelernt"),
                }
            }
        });
        egui::CollapsingHeader::new("Mailing, Individualfelder, Preis, Datenschutz").id_salt("crm").show(ui, |ui| {
            egui::Grid::new("crm_g").num_columns(6).show(ui, |ui| {
                for i in 0..5 {
                    ui.label(format!("Mailing {}", i + 1));
                    ui.add(egui::TextEdit::singleline(&mut g.mail[i]).desired_width(70.0));
                    ui.label(format!("Individuell {}", i + 1));
                    ui.add(egui::TextEdit::singleline(&mut g.ind[i]).desired_width(90.0));
                    ui.end_row();
                }
            });
            ui.horizontal(|ui| {
                ui.label("Firmen-/Individualpreis €");
                let mut p = g.special_price_cents.map(fmt_input).unwrap_or_default();
                if ui.add(egui::TextEdit::singleline(&mut p).desired_width(70.0)).changed() {
                    g.special_price_cents = parse_euro(&p);
                }
                ui.label("Farbe");
                for (c, name) in [("", "–"), ("vip", "VIP"), ("stamm", "Stammgast"), ("achtung", "Achtung")] {
                    ui.selectable_value(&mut g.color, c.to_string(), name);
                }
            });
            ui.label("Geschützte Notiz (nur Leitung)");
            ui.add(egui::TextEdit::multiline(&mut g.protected_notes).desired_rows(1).desired_width(300.0));
            let before = g.consent_marketing;
            ui.checkbox(&mut g.consent_marketing, "Einwilligung Werbung/Newsletter");
            if g.id != 0 && before != g.consent_marketing {
                let _ = self.db.record_consent(g.id, "marketing", g.consent_marketing, "im Gäste-Fenster geändert");
            }
            if g.id == 0 {
                return;
            }
            let (rev, stays, nights) = self.db.guest_revenue(g.id).unwrap_or((0, 0, 0));
            ui.label(format!("Umsatz {} · {stays} Aufenthalte · {nights} Nächte", euro(rev)));
            for (ts, user, kind, given, note) in self.db.consents(g.id).unwrap_or_default().into_iter().take(5) {
                ui.small(format!("{ts} {user}: {kind} {} {note}", if given { "erteilt" } else { "widerrufen" }));
            }
            for (o, rel) in self.db.guest_links(g.id).unwrap_or_default() {
                ui.horizontal(|ui| {
                    ui.label(format!("Verknüpft: {} ({rel})", o.display()));
                    if ui.small_button("lösen").clicked() {
                        let _ = self.db.unlink_guests(g.id, o.id);
                    }
                });
            }
            let mut other = None;
            self.guest_picker(ui, &format!("link{}", g.id), "Familie/Partner verknüpfen", &mut other);
            if let Some(o) = other {
                let res = self.db.link_guests(g.id, o, "Familie/Partner");
                self.report(res);
            }
            for c in self.db.cards(g.id).unwrap_or_default() {
                ui.horizontal(|ui| {
                    ui.small(format!("Karte {} **** {} {} {}", c.brand, c.last4, c.holder, c.expiry));
                    if ui.small_button("×").clicked() {
                        let _ = self.db.delete_card(c.id);
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.x.card.brand).hint_text("Visa/MC").desired_width(50.0));
                ui.add(egui::TextEdit::singleline(&mut self.x.card.last4).hint_text("letzte 4").desired_width(40.0));
                ui.add(egui::TextEdit::singleline(&mut self.x.card.expiry).hint_text("MM/JJ").desired_width(45.0));
                if ui.small_button("Karte speichern").on_hover_text("Nur maskiert, nie die volle Nummer").clicked() {
                    self.x.card.guest_id = g.id;
                    self.x.card.holder = g.display();
                    let res = self.db.save_card(&self.x.card);
                    if self.report(res).is_some() {
                        self.x.card = Card::default();
                    }
                }
            });
            ui.horizontal(|ui| {
                if ui.button("Auskunft (DSGVO)").clicked() {
                    self.invoice_view = self.db.guest_data_export(g.id).ok();
                }
                if ui.button("Anonymisieren").on_hover_text("Personendaten entfernen, Rechnungen bleiben").clicked() {
                    let res = self.db.anonymize_guest(g.id);
                    if self.report(res).is_some() {
                        self.ok("Adresse anonymisiert");
                    }
                }
            });
        });
    }
}
