//! Einrichtung und Einstellungen: Hotelstammdaten, Kategorien, Zimmer, Daten & Backup, Protokoll.

use crate::paths::{self, fmt_input, parse_euro};
use crate::{App, CatRow, RoomRow};
use eframe::egui::{self, Color32};
use hokesteral_core::*;

#[derive(Default)]
pub(crate) struct SettingsState {
    pub name: String,
    pub street: String,
    pub zip: String,
    pub city: String,
    pub phone: String,
    pub email: String,
    pub vat_id: String,
    pub iban: String,
    pub city_tax: String,
    pub breakfast: String,
    pub footer: String,
    pub cat_rows: Vec<CatRow>,
    pub room_rows: Vec<RoomRow>,
    pub new_cat_name: String,
    pub new_cat_price: String,
    pub new_cat_cap: i64,
    pub range_from: i64,
    pub range_to: i64,
    pub range_cat: i64,
    pub range_floor: i64,
    pub show_log: bool,
}

impl SettingsState {
    pub fn load(&mut self, h: &Hotel, cats: &[Category], rooms: &[Room]) {
        self.name = h.name.clone();
        self.street = h.street.clone();
        self.zip = h.zip.clone();
        self.city = h.city.clone();
        self.phone = h.phone.clone();
        self.email = h.email.clone();
        self.vat_id = h.vat_id.clone();
        self.iban = h.iban.clone();
        self.city_tax = fmt_input(h.city_tax_cents);
        self.breakfast = fmt_input(h.breakfast_cents);
        self.footer = h.invoice_footer.clone();
        self.cat_rows = cats.iter().map(|c| CatRow { c: c.clone(), price: fmt_input(c.price_cents) }).collect();
        self.room_rows = rooms.iter().map(|r| RoomRow { id: r.id, number: r.number.clone(), category_id: r.category_id, floor: r.floor }).collect();
        if self.new_cat_cap == 0 {
            self.new_cat_cap = 2;
        }
        if self.range_floor == 0 && self.range_from == 0 {
            self.range_from = 101;
            self.range_to = 110;
            self.range_floor = 1;
        }
        if !cats.iter().any(|c| c.id == self.range_cat) {
            self.range_cat = cats.first().map(|c| c.id).unwrap_or(0);
        }
    }
}

fn step(ui: &mut egui::Ui, done: bool, text: &str) {
    if done {
        ui.colored_label(Color32::from_rgb(110, 200, 130), format!("[erledigt] {text}"));
    } else {
        ui.colored_label(Color32::from_rgb(230, 160, 60), format!("[offen] {text}"));
    }
}

impl App {
    pub fn settings_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            if self.needs_setup() {
                ui.heading("Willkommen bei HoKesteral");
                ui.label("Bitte richten Sie zuerst Ihr Hotel ein. Danach stehen alle Funktionen zur Verfügung.");
                ui.add_space(4.0);
                step(ui, self.hotel.is_configured(), "1. Hotelstammdaten speichern");
                step(ui, !self.cats.is_empty(), "2. Mindestens eine Zimmerkategorie anlegen");
                step(ui, !self.rooms.is_empty(), "3. Zimmer anlegen");
                ui.separator();
            } else {
                ui.heading("Einstellungen");
            }
            self.hotel_section(ui);
            ui.add_space(8.0);
            self.category_section(ui);
            ui.add_space(8.0);
            self.room_section(ui);
            if !self.needs_setup() {
                ui.add_space(8.0);
                self.data_section(ui);
            }
        });
    }

    fn hotel_section(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(egui::RichText::new("Hotel und Rechnung").heading(), |ui| {
            egui::Grid::new("hotelgrid").num_columns(2).spacing([10.0, 6.0]).show(ui, |ui| {
                let s = &mut self.s;
                for (label, field) in [
                    ("Hotelname *", &mut s.name),
                    ("Straße", &mut s.street),
                    ("PLZ", &mut s.zip),
                    ("Ort", &mut s.city),
                    ("Telefon", &mut s.phone),
                    ("E-Mail", &mut s.email),
                    ("USt-IdNr. / Steuernr.", &mut s.vat_id),
                    ("IBAN", &mut s.iban),
                    ("Kurtaxe je Person/Nacht €", &mut s.city_tax),
                    ("Frühstück je Person/Nacht €", &mut s.breakfast),
                ] {
                    ui.label(label);
                    ui.add(egui::TextEdit::singleline(field).desired_width(300.0));
                    ui.end_row();
                }
                ui.label("Rechnungsfuß");
                ui.add(egui::TextEdit::multiline(&mut s.footer).desired_rows(3).desired_width(300.0).hint_text("z. B. Zahlbar sofort ohne Abzug."));
                ui.end_row();
            });
            ui.small("Kurtaxe/Beherbergungssteuer: 0 = keine. Satz und Befreiungen richten sich nach der Satzung Ihrer Gemeinde.");
            if ui.button("Speichern").clicked() {
                let (Some(tax), Some(bf)) = (parse_euro(&self.s.city_tax), parse_euro(&self.s.breakfast)) else {
                    self.err("Kurtaxe und Frühstück müssen gültige Beträge sein");
                    return;
                };
                let h = Hotel {
                    name: self.s.name.clone(),
                    street: self.s.street.clone(),
                    zip: self.s.zip.clone(),
                    city: self.s.city.clone(),
                    phone: self.s.phone.clone(),
                    email: self.s.email.clone(),
                    vat_id: self.s.vat_id.clone(),
                    iban: self.s.iban.clone(),
                    city_tax_cents: tax,
                    breakfast_cents: bf,
                    invoice_footer: self.s.footer.clone(),
                    ..self.hotel.clone()
                };
                let res = self.db.save_hotel(&h);
                if self.report(res).is_some() {
                    self.reload();
                    self.ok("Hotelstammdaten gespeichert");
                }
            }
        });
    }

    fn category_section(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(egui::RichText::new("Zimmerkategorien").heading(), |ui| {
            ui.small("Der Preis ist der Standardpreis je Nacht inklusive MwSt.");
            let mut save: Option<usize> = None;
            let mut delete: Option<i64> = None;
            egui::Grid::new("catgrid").num_columns(5).spacing([10.0, 6.0]).show(ui, |ui| {
                ui.strong("Name");
                ui.strong("Preis €");
                ui.strong("Personen");
                ui.label("");
                ui.label("");
                ui.end_row();
                for (i, row) in self.s.cat_rows.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut row.c.name).desired_width(180.0));
                    ui.add(egui::TextEdit::singleline(&mut row.price).desired_width(80.0));
                    ui.add(egui::DragValue::new(&mut row.c.capacity).range(1..=20));
                    if ui.button("Speichern").clicked() {
                        save = Some(i);
                    }
                    if ui.button("Löschen").clicked() {
                        delete = Some(row.c.id);
                    }
                    ui.end_row();
                }
                ui.add(egui::TextEdit::singleline(&mut self.s.new_cat_name).hint_text("Neue Kategorie").desired_width(180.0));
                ui.add(egui::TextEdit::singleline(&mut self.s.new_cat_price).hint_text("0,00").desired_width(80.0));
                ui.add(egui::DragValue::new(&mut self.s.new_cat_cap).range(1..=20));
                if ui.button("Hinzufügen").clicked() {
                    match parse_euro(&self.s.new_cat_price) {
                        Some(p) => {
                            let res = self.db.add_category(&self.s.new_cat_name, p, self.s.new_cat_cap);
                            if self.report(res).is_some() {
                                self.s.new_cat_name.clear();
                                self.s.new_cat_price.clear();
                                self.reload();
                            }
                        }
                        None => self.err("Bitte einen gültigen Preis eingeben"),
                    }
                }
                ui.end_row();
            });
            if let Some(i) = save {
                let row = &self.s.cat_rows[i];
                match parse_euro(&row.price) {
                    Some(p) => {
                        let c = Category { price_cents: p, ..row.c.clone() };
                        let res = self.db.update_category(&c);
                        if self.report(res).is_some() {
                            self.reload();
                            self.ok("Kategorie gespeichert");
                        }
                    }
                    None => self.err("Ungültiger Preis"),
                }
            }
            if let Some(id) = delete {
                let res = self.db.delete_category(id);
                if self.report(res).is_some() {
                    self.reload();
                }
            }
        });
    }

    fn room_section(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(egui::RichText::new("Zimmer").heading(), |ui| {
            if !self.s.cat_rows.is_empty() {
                ui.strong("Mehrere Zimmer auf einmal anlegen");
                ui.horizontal(|ui| {
                    ui.label("Nummern von");
                    ui.add(egui::DragValue::new(&mut self.s.range_from));
                    ui.label("bis");
                    ui.add(egui::DragValue::new(&mut self.s.range_to));
                    ui.label("Etage");
                    ui.add(egui::DragValue::new(&mut self.s.range_floor));
                    let cname = self.cat_name(self.s.range_cat);
                    egui::ComboBox::from_id_salt("rangecat").selected_text(cname).show_ui(ui, |ui| {
                        for c in &self.cats {
                            ui.selectable_value(&mut self.s.range_cat, c.id, &c.name);
                        }
                    });
                    if ui.button("Anlegen").clicked() {
                        let res = self.db.add_room_range(self.s.range_from, self.s.range_to, self.s.range_cat, self.s.range_floor);
                        if let Some(n) = self.report(res) {
                            self.reload();
                            self.ok(&format!("{n} Zimmer angelegt (vorhandene Nummern wurden übersprungen)"));
                        }
                    }
                });
                ui.add_space(6.0);
            } else {
                ui.label("Bitte zuerst eine Kategorie anlegen.");
            }
            let mut save: Option<usize> = None;
            let mut delete: Option<i64> = None;
            egui::Grid::new("roomgrid").num_columns(5).spacing([10.0, 4.0]).show(ui, |ui| {
                for h in ["Nummer", "Kategorie", "Etage", "", ""] {
                    ui.strong(h);
                }
                ui.end_row();
                let cats = self.cats.clone();
                for (i, row) in self.s.room_rows.iter_mut().enumerate() {
                    ui.add(egui::TextEdit::singleline(&mut row.number).desired_width(70.0));
                    let name = cats.iter().find(|c| c.id == row.category_id).map(|c| c.name.clone()).unwrap_or_default();
                    egui::ComboBox::from_id_salt(("roomcat", row.id)).selected_text(name).width(150.0).show_ui(ui, |ui| {
                        for c in &cats {
                            ui.selectable_value(&mut row.category_id, c.id, &c.name);
                        }
                    });
                    ui.add(egui::DragValue::new(&mut row.floor));
                    if ui.button("Speichern").clicked() {
                        save = Some(i);
                    }
                    if ui.button("Löschen").clicked() {
                        delete = Some(row.id);
                    }
                    ui.end_row();
                }
            });
            if let Some(i) = save {
                let r = &self.s.room_rows[i];
                let res = self.db.update_room(r.id, &r.number, r.category_id, r.floor);
                if self.report(res).is_some() {
                    self.reload();
                    self.ok("Zimmer gespeichert");
                }
            }
            if let Some(id) = delete {
                let res = self.db.delete_room(id);
                if self.report(res).is_some() {
                    self.reload();
                }
            }
        });
    }

    fn data_section(&mut self, ui: &mut egui::Ui) {
        ui.collapsing(egui::RichText::new("Daten, Backup und Protokoll").heading(), |ui| {
            ui.label(format!("Datenordner: {}", paths::data_dir().display()));
            ui.label(format!("Datenbank: {} (Schema {})", paths::db_path(self.demo).display(), self.db.schema_version().unwrap_or(0)));
            ui.small("Ein Backup pro Tag wird beim Start automatisch angelegt (die letzten 14 bleiben erhalten).");
            ui.small("Wiederherstellen: Programm schließen, die Datenbankdatei durch eine Sicherung aus dem Ordner Backups ersetzen, Programm starten.");
            ui.horizontal(|ui| {
                if ui.button("Backup jetzt anlegen").clicked() {
                    let name = format!("hokesteral-manuell-{}.db", chrono::Local::now().format("%Y-%m-%d_%H%M%S"));
                    let path = paths::backups_dir().join(name);
                    let res = self.db.backup_to(&path.to_string_lossy());
                    if self.report(res).is_some() {
                        self.ok(&format!("Backup angelegt: {}", path.display()));
                    }
                }
                if ui.button("Datenordner öffnen").clicked() {
                    if let Err(e) = paths::open_path(&paths::data_dir()) {
                        self.err(&format!("Ordner konnte nicht geöffnet werden: {e}"));
                    }
                }
                ui.checkbox(&mut self.s.show_log, "Änderungsprotokoll anzeigen");
            });
            if self.s.show_log {
                egui::ScrollArea::vertical().max_height(260.0).show(ui, |ui| {
                    egui::Grid::new("auditgrid").striped(true).spacing([14.0, 2.0]).show(ui, |ui| {
                        for (ts, action, detail) in self.db.audit_log(200).unwrap_or_default() {
                            ui.label(ts);
                            ui.label(action);
                            ui.label(detail);
                            ui.end_row();
                        }
                    });
                });
            }
        });
    }
}
