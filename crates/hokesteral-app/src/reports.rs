//! Berichte: Kennzahlen, Umsatz, Zahlungen, Nachtabschluss, CSV-Export.

use crate::{date_button, App};
use chrono::{Datelike, Duration, NaiveDate};
use eframe::egui::{self, Color32};
use egui_extras::{Column, TableBuilder};
use hokesteral_core::*;
use hokesteral_core::pdf;

pub(crate) struct ReportState {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub audit: Option<(NaiveDate, usize, Vec<String>)>,
    pub confirm: bool,
    pub acc: Vec<(String, String)>,
    pub maint: Vec<String>,
}
impl ReportState {
    pub fn new(today: NaiveDate) -> Self {
        let from = today.with_day(1).unwrap_or(today);
        ReportState { from, to: today, audit: None, confirm: false, acc: vec![], maint: vec![] }
    }
}

fn csv_cents(c: i64) -> String {
    format!("{}{},{:02}", if c < 0 { "-" } else { "" }, c.abs() / 100, c.abs() % 100)
}

fn kind_label(k: &str) -> &str {
    match k {
        "lodging" => "Logis",
        "breakfast" => "Frühstück",
        "citytax" => "Kurtaxe",
        "extra" => "Sonstige Leistungen",
        other => other,
    }
}

impl App {
    pub fn reports_tab(&mut self, ui: &mut egui::Ui) {
        egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.heading("Berichte");
            ui.horizontal_wrapped(|ui| {
                ui.label("Von");
                date_button(ui, "rep_from", &mut self.r.from);
                ui.label("bis");
                date_button(ui, "rep_to", &mut self.r.to);
                if self.r.to < self.r.from {
                    self.r.to = self.r.from;
                }
                if ui.button("Heute").clicked() {
                    self.r.from = self.today;
                    self.r.to = self.today;
                }
                if ui.button("Dieser Monat").clicked() {
                    self.r.from = self.today.with_day(1).unwrap_or(self.today);
                    self.r.to = self.today;
                }
                if ui.button("Letzter Monat").clicked() {
                    let first = self.today.with_day(1).unwrap_or(self.today);
                    let last = first - Duration::days(1);
                    self.r.from = last.with_day(1).unwrap_or(last);
                    self.r.to = last;
                }
                if ui.button("Dieses Jahr").clicked() {
                    self.r.from = NaiveDate::from_ymd_opt(self.today.year(), 1, 1).unwrap_or(self.today);
                    self.r.to = self.today;
                }
            });
            let (from, to) = (self.r.from, self.r.to);
            if (to - from).num_days() > 731 {
                ui.colored_label(Color32::from_rgb(230, 160, 60), "Bitte höchstens zwei Jahre auf einmal auswerten.");
                return;
            }
            let days = self.db.daily_stats(from, to + Duration::days(1)).unwrap_or_default();
            let k = kpis(&days);
            ui.add_space(6.0);
            egui::Grid::new("kpi").num_columns(2).spacing([30.0, 4.0]).show(ui, |ui| {
                ui.label("Belegte Zimmernächte");
                ui.strong(format!("{} von {}", k.occupied_nights, k.available_nights));
                ui.end_row();
                ui.label("Auslastung");
                ui.strong(format!("{:.1} %", k.occupancy_pct));
                ui.end_row();
                ui.label("Logisumsatz netto");
                ui.strong(euro(k.lodging_net_cents));
                ui.end_row();
                ui.label("ADR (Ø Zimmerpreis netto)");
                ui.strong(euro(k.adr_cents));
                ui.end_row();
                ui.label("RevPAR (netto je verfügbarem Zimmer)");
                ui.strong(euro(k.revpar_cents));
                ui.end_row();
            });
            ui.small("Belegung zählt definitive, eingecheckte und ausgecheckte Reservierungen, keine Optionen. Umsätze nach Leistungsdatum der Buchung.");

            ui.add_space(8.0);
            ui.columns(3, |c| {
                c[0].strong("Umsatz je Steuersatz (brutto)");
                for l in self.db.revenue_by_vat(from, to).unwrap_or_default() {
                    if l.rate == 0 {
                        c[0].label(format!("nicht steuerbar: {}", euro(l.gross)));
                    } else {
                        c[0].label(format!("{} %: {}  (netto {}, MwSt {})", l.rate, euro(l.gross), euro(l.net), euro(l.vat)));
                    }
                }
                c[1].strong("Umsatz je Art (brutto)");
                for (kind, v) in self.db.revenue_by_kind(from, to).unwrap_or_default() {
                    c[1].label(format!("{}: {}", kind_label(&kind), euro(v)));
                }
                c[2].strong("Zahlungen (Kassenbericht)");
                let pays = self.db.payments_by_method(from, to).unwrap_or_default();
                for (m, v) in &pays {
                    c[2].label(format!("{m}: {}", euro(*v)));
                }
                c[2].label(format!("Summe: {}", euro(pays.iter().map(|p| p.1).sum())));
            });

            ui.add_space(8.0);
            ui.horizontal(|ui| {
                ui.strong("Tageswerte");
                if ui.button("Als CSV exportieren").clicked() {
                    let mut s = String::from("\u{feff}Datum;Belegt;Verfügbar;Personen;Logis netto (EUR)\n");
                    for d in &days {
                        s += &format!("{};{};{};{};{}\n", d.date.format("%d.%m.%Y"), d.occupied, d.available, d.persons, csv_cents(d.lodging_net_cents));
                    }
                    self.save_and_open(&format!("Bericht-{}-bis-{}.csv", from, to), s.into_bytes());
                }
            });
            ui.push_id("daystable", |ui| {
                TableBuilder::new(ui)
                    .striped(true)
                    .max_scroll_height(240.0)
                    .column(Column::exact(110.0))
                    .column(Column::exact(70.0))
                    .column(Column::exact(90.0))
                    .column(Column::exact(80.0))
                    .column(Column::remainder())
                    .header(20.0, |mut h| {
                        for t in ["Datum", "Belegt", "Verfügbar", "Personen", "Logis netto"] {
                            h.col(|ui| {
                                ui.strong(t);
                            });
                        }
                    })
                    .body(|body| {
                        body.rows(20.0, days.len(), |mut row| {
                            let d = &days[row.index()];
                            row.col(|ui| {
                                ui.label(d.date.format("%a %d.%m.%Y").to_string());
                            });
                            row.col(|ui| {
                                ui.label(d.occupied.to_string());
                            });
                            row.col(|ui| {
                                ui.label(d.available.to_string());
                            });
                            row.col(|ui| {
                                ui.label(d.persons.to_string());
                            });
                            row.col(|ui| {
                                ui.label(euro(d.lodging_net_cents));
                            });
                        });
                    });
            });

            ui.add_space(12.0);
            ui.separator();
            self.night_audit_ui(ui);
            ui.separator();
            self.exports_ui(ui);
        });
    }
}

impl App {
    fn print_stack(&mut self, name: &str, day: NaiveDate) {
        let stack = self.db.report_stack(name).unwrap_or_default();
        if stack.is_empty() {
            return self.err("Dieser Stapel ist leer. Berichte unter „Listen“ hinzufügen");
        }
        let mut n = 0;
        for id in stack {
            if let Ok(t) = self.db.run_report(&id, day, day) {
                let path = crate::paths::docs_dir().join(format!("Stapel-{name}-{id}-{day}.pdf"));
                if std::fs::write(&path, pdf::table_pdf(&self.hotel, &t)).is_ok() {
                    n += 1;
                    let _ = crate::paths::open_path(&path);
                }
            }
        }
        self.ok(&format!("{n} Berichte des Stapels „{name}“ erzeugt"));
    }

    fn night_audit_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Tagesabschluss");
        let day = self.db.business_date(self.today).unwrap_or(self.today);
        ui.label(format!("Hoteldatum (abzuschließender Tag): {}", date_de(day)));
        if day > self.today {
            ui.colored_label(Color32::from_rgb(230, 160, 60), "Der heutige Tag ist bereits abgeschlossen.");
        }
        ui.horizontal(|ui| {
            if ui.button("Stapel „vor Abschluss“ drucken").clicked() {
                self.print_stack("vor", day);
            }
            if ui.button("Stapel „nach Abschluss“ drucken").clicked() {
                self.print_stack("nach", day);
            }
        });
        ui.strong("1. Prüfung");
        let arrivals = self.db.pending_arrivals(day).unwrap_or_default();
        let overdue = self.db.overdue_departures(day).unwrap_or_default();
        let options = self.db.expiring_options(day).unwrap_or_default();
        if arrivals.is_empty() && overdue.is_empty() && options.is_empty() {
            ui.colored_label(Color32::from_rgb(110, 200, 130), "Keine offenen Punkte.");
        }
        for r in &arrivals {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Anreise nicht eingecheckt: {} {} ({})", r.id, self.guest_name(r.guest_id), date_de(r.arrival)));
                if ui.small_button("Einchecken").clicked() {
                    let res = self.db.check_in(r.id, day);
                    self.report(res);
                }
                if ui.small_button("No-Show").clicked() {
                    let res = self.db.mark_no_show(r.id, 0, day);
                    self.report(res);
                }
                if ui.small_button("Stornieren").clicked() {
                    let res = self.db.cancel_reservation(r.id);
                    self.report(res);
                }
            });
        }
        for r in &overdue {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Abreise überfällig: {} {} (Zi. {})", r.id, self.guest_name(r.guest_id), self.room_no(r.room_id)));
                if ui.small_button("Um eine Nacht verlängern").clicked() {
                    let res = self.db.extend_one_night(r.id, day);
                    self.report(res);
                }
                if ui.small_button("Öffnen").clicked() {
                    self.selected = Some(r.id);
                    self.tab = crate::Tab::Reservations;
                }
            });
        }
        for r in &options {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("Option abgelaufen: {} {}", r.id, self.guest_name(r.guest_id)));
                if ui.small_button("Definitiv").clicked() {
                    let res = self.db.set_status(r.id, Status::Definite);
                    self.report(res);
                }
                if ui.small_button("Stornieren").clicked() {
                    let res = self.db.cancel_reservation(r.id);
                    self.report(res);
                }
            });
        }
        let due = self.db.overdue_debitors(day).unwrap_or_default();
        if !due.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::from_rgb(230, 160, 60), format!("{} überfällige Debitoren", due.len()));
                if ui.button("Alle mahnen (E-Mail, sonst Brief)").clicked() {
                    let (mut mailed, mut letters) = (0, 0);
                    for x in &due {
                        if let Ok(text) = self.db.remind_debitor(x.id, day) {
                            let mail = x.guest_id.and_then(|g| self.db.guest(g).ok().flatten()).map(|g| g.email).unwrap_or_default();
                            let sent = !mail.is_empty() && crate::mail::send(&self.db, &mail, "Zahlungserinnerung", &text, None).is_ok();
                            if sent {
                                mailed += 1;
                            } else {
                                letters += 1;
                                let pdfb = pdf::letter_pdf(&self.hotel, "Zahlungserinnerung", &text);
                                let _ = std::fs::write(crate::paths::docs_dir().join(format!("Mahnung-{}-{day}.pdf", x.id)), pdfb);
                            }
                            let _ = self.db.add_correspondence(x.guest_id, None, "Mahnung", "Zahlungserinnerung", &text, "");
                        }
                    }
                    self.ok(&format!("{mailed} Erinnerungen per E-Mail, {letters} als Brief (PDF im Dokumentordner)"));
                }
            });
        }
        ui.strong("2. Abschluss");
        ui.checkbox(&mut self.r.confirm, "Offene Punkte geprüft. Tag wirklich abschließen?");
        if ui.add_enabled(self.r.confirm, egui::Button::new(format!("Tagesabschluss {} durchführen", date_de(day)))).clicked() {
            self.r.confirm = false;
            let res = self.db.run_night_audit(day);
            if let Some((posted, issues)) = self.report(res) {
                let bak = crate::paths::backups_dir().join(format!("hokesteral-abschluss-{day}-{}.db", chrono::Local::now().format("%H%M%S")));
                let b = self.db.backup_to(&bak.to_string_lossy());
                self.r.audit = Some((day, posted, issues));
                match b {
                    Ok(()) => self.ok("Tagesabschluss durchgeführt, Datensicherung angelegt"),
                    Err(e) => self.err(&format!("Tagesabschluss durchgeführt, aber Sicherung fehlgeschlagen: {e}")),
                }
                if !self.db.report_stack("nach").unwrap_or_default().is_empty() {
                    self.print_stack("nach", day);
                }
            }
        }
        if let Some((d, posted, issues)) = &self.r.audit {
            ui.label(format!("Abschluss {}: {posted} Buchungen erzeugt.", date_de(*d)));
            for i in issues {
                ui.colored_label(Color32::from_rgb(230, 160, 60), i);
            }
        }
    }

    fn exports_ui(&mut self, ui: &mut egui::Ui) {
        ui.heading("Exporte und Datenpflege");
        if self.r.acc.is_empty() {
            self.r.acc = self.db.datev_accounts().map(|a| a.to_vec()).unwrap_or_default();
        }
        egui::CollapsingHeader::new("DATEV-Konten (SKR03-Vorgabe)").show(ui, |ui| {
            let names = ["Erlöse 7 %", "Erlöse 19 %", "Erlöse nicht steuerbar", "Debitor (Sammelkonto)", "Kasse", "Bank", "Beraternummer"];
            egui::Grid::new("datev").show(ui, |ui| {
                for (i, (_, v)) in self.r.acc.iter_mut().enumerate() {
                    ui.label(names[i]);
                    ui.add(egui::TextEdit::singleline(v).desired_width(80.0));
                    ui.end_row();
                }
            });
            if ui.button("Konten speichern").clicked() {
                for (k, v) in self.r.acc.clone() {
                    let _ = self.db.set_setting(&k, v.trim());
                }
                self.ok("DATEV-Konten gespeichert");
            }
        });
        ui.horizontal_wrapped(|ui| {
            if ui.button(format!("DATEV-Export {} – {}", date_de(self.r.from), date_de(self.r.to))).clicked() {
                let res = self.db.datev_export(self.r.from, self.r.to);
                if let Some(s) = self.report(res) {
                    // DATEV erwartet Windows-1252; Umlaute werden ersetzt
                    let bytes: Vec<u8> = s.chars().map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' }).collect();
                    self.save_and_open(&format!("EXTF_Buchungsstapel_{}_{}.csv", self.r.from, self.r.to), bytes);
                }
            }
            if ui.button("E-Rechnungen (XML) des Zeitraums").clicked() {
                let invs = self.db.invoice_archive("", self.r.from, self.r.to).unwrap_or_default();
                let mut n = 0;
                for inv in &invs {
                    if let Ok(x) = self.db.xrechnung(inv) {
                        if std::fs::write(crate::paths::docs_dir().join(format!("{}.xml", inv.number)), x).is_ok() {
                            n += 1;
                        }
                    }
                }
                self.ok(&format!("{n} E-Rechnungen gespeichert in {}", crate::paths::docs_dir().display()));
            }
            if ui.button("Datenpflege (prüfen, indizieren)").clicked() {
                let res = self.db.maintenance();
                if let Some(v) = self.report(res) {
                    self.r.maint = v;
                }
            }
        });
        for m in &self.r.maint {
            ui.label(m);
        }
        ui.small("DATEV und E-Rechnung folgen den öffentlichen Formatbeschreibungen, sind aber nicht offiziell geprüft. Bitte vor Nutzung mit dem Steuerbüro abstimmen.");
    }
}
