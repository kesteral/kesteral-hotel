//! Listenansichten: Reservierungen, Gäste, Housekeeping.

use crate::{detail::GuestForm, status_color, App};
use eframe::egui::{self, Color32, Sense};
use egui_extras::{Column, TableBuilder};
use hokesteral_core::*;

impl App {
    pub fn reservations(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Reservierungen");
            if ui.button("+ Neu").clicked() {
                self.open_new_res(None, self.today);
            }
            ui.label("Suche:");
            ui.add(egui::TextEdit::singleline(&mut self.res_filter).hint_text("Name oder Nummer").desired_width(180.0));
            ui.checkbox(&mut self.show_closed, "auch abgeschlossene/stornierte");
        });
        let list = self.db.search_reservations(&self.res_filter, self.show_closed).unwrap_or_default();
        if list.is_empty() {
            ui.add_space(8.0);
            ui.label("Keine Reservierungen gefunden.");
            return;
        }
        let mut clicked = None;
        TableBuilder::new(ui)
            .striped(true)
            .sense(Sense::click())
            .column(Column::exact(50.0))
            .column(Column::initial(220.0))
            .column(Column::exact(60.0))
            .column(Column::exact(100.0))
            .column(Column::exact(100.0))
            .column(Column::exact(60.0))
            .column(Column::remainder())
            .header(22.0, |mut h| {
                for t in ["Nr", "Gast", "Zimmer", "Anreise", "Abreise", "Nächte", "Status"] {
                    h.col(|ui| {
                        ui.strong(t);
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, list.len(), |mut row| {
                    let r = &list[row.index()];
                    row.set_selected(self.selected == Some(r.id));
                    row.col(|ui| {
                        ui.label(r.id.to_string());
                    });
                    row.col(|ui| {
                        ui.label(self.guest_name(r.guest_id));
                    });
                    row.col(|ui| {
                        ui.label(self.room_no(r.room_id));
                    });
                    row.col(|ui| {
                        ui.label(date_de(r.arrival));
                    });
                    row.col(|ui| {
                        ui.label(date_de(r.departure));
                    });
                    row.col(|ui| {
                        ui.label(r.nights().to_string());
                    });
                    row.col(|ui| {
                        ui.colored_label(status_color(r.status), r.status.label());
                    });
                    if row.response().clicked() {
                        clicked = Some(r.id);
                    }
                });
            });
        if clicked.is_some() {
            self.selected = clicked;
        }
    }

    pub fn guests(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Gäste");
            ui.label("Suche:");
            ui.add(egui::TextEdit::singleline(&mut self.guest_filter).hint_text("Name, Firma, Ort, E-Mail").desired_width(220.0));
            if ui.button("+ Neuer Gast").clicked() {
                self.edit_guest = Some(GuestForm::new(Guest { country: "DE".into(), nationality: "DE".into(), ..Default::default() }));
            }
        });
        let list = self.db.guests(&self.guest_filter).unwrap_or_default();
        if list.is_empty() {
            ui.add_space(8.0);
            ui.label(if self.guest_filter.is_empty() { "Noch keine Gäste angelegt." } else { "Keine Treffer." });
            return;
        }
        let mut open = None;
        TableBuilder::new(ui)
            .striped(true)
            .sense(Sense::click())
            .column(Column::initial(210.0))
            .column(Column::initial(160.0))
            .column(Column::initial(180.0))
            .column(Column::initial(210.0))
            .column(Column::remainder())
            .header(22.0, |mut h| {
                for t in ["Name", "Firma", "Ort", "E-Mail", "Telefon"] {
                    h.col(|ui| {
                        ui.strong(t);
                    });
                }
            })
            .body(|body| {
                body.rows(24.0, list.len(), |mut row| {
                    let g = &list[row.index()];
                    for t in [g.display(), g.company.clone(), format!("{} {}", g.zip, g.city), g.email.clone(), g.phone.clone()] {
                        row.col(|ui| {
                            ui.label(t);
                        });
                    }
                    if row.response().clicked() {
                        open = Some(g.clone());
                    }
                });
            });
        ui.label("Klick auf eine Zeile öffnet den Gast.");
        if let Some(g) = open {
            self.edit_guest = Some(GuestForm::new(g));
        }
    }

    pub fn housekeeping(&mut self, ui: &mut egui::Ui) {
        ui.heading("Housekeeping");
        let rooms = self.rooms.clone();
        let inhouse: Vec<i64> = self.db.inhouse().unwrap_or_default().iter().filter_map(|r| r.room_id).collect();
        let mut change: Option<(i64, Housekeeping)> = None;
        egui::ScrollArea::vertical().show(ui, |ui| {
            egui::Grid::new("hk").striped(true).num_columns(5).spacing([24.0, 6.0]).show(ui, |ui| {
                for h in ["Zimmer", "Kategorie", "Belegt", "Status", "Setzen"] {
                    ui.strong(h);
                }
                ui.end_row();
                for r in &rooms {
                    ui.label(&r.number);
                    ui.label(self.cat_name(r.category_id));
                    ui.label(if inhouse.contains(&r.id) { "Gast im Haus" } else { "" });
                    let c = match r.hk {
                        Housekeeping::Clean | Housekeeping::Inspected => Color32::from_rgb(110, 200, 130),
                        Housekeeping::Dirty => Color32::from_rgb(230, 160, 60),
                        Housekeeping::OutOfOrder => Color32::GRAY,
                    };
                    ui.colored_label(c, r.hk.label());
                    ui.horizontal(|ui| {
                        for hk in [Housekeeping::Dirty, Housekeeping::Clean, Housekeeping::Inspected, Housekeeping::OutOfOrder] {
                            if r.hk != hk && ui.small_button(hk.label()).clicked() {
                                change = Some((r.id, hk));
                            }
                        }
                    });
                    ui.end_row();
                }
            });
        });
        if let Some((id, hk)) = change {
            let res = self.db.set_housekeeping(id, hk);
            self.report(res);
            self.reload();
        }
    }
}
