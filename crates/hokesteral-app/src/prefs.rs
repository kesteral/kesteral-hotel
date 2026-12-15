//! Weitere Einstellungen: Dokumente (Layout, Sprache, Kopien je Finanzweg), Statusfarben,
//! Arbeitsplatz-Einstellungen (lokal je PC), Business-Pakete und Marketingaktionen.

use crate::paths::{fmt_input, parse_euro};
use crate::{date_button, App, Tab};
use eframe::egui::{self, Color32};
use hokesteral_core::*;
use std::sync::RwLock;

pub const STATUSES: [Status; 7] = [Status::Option, Status::Tentative, Status::Definite, Status::CheckedIn, Status::CheckedOut, Status::NoShow, Status::Cancelled];
static COLORS: RwLock<[Option<Color32>; 7]> = RwLock::new([None; 7]);

fn idx(s: Status) -> usize {
    STATUSES.iter().position(|x| *x == s).unwrap_or(0)
}
pub fn custom_color(s: Status) -> Option<Color32> {
    COLORS.read().ok().and_then(|c| c[idx(s)])
}
fn hex(c: Color32) -> String {
    format!("#{:02x}{:02x}{:02x}", c.r(), c.g(), c.b())
}
fn parse_hex(s: &str) -> Option<Color32> {
    let s = s.trim().trim_start_matches('#');
    if s.len() != 6 {
        return None;
    }
    let v = u32::from_str_radix(s, 16).ok()?;
    Some(Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8))
}
pub fn load_colors(db: &Db) {
    if let Ok(mut c) = COLORS.write() {
        for (i, s) in STATUSES.iter().enumerate() {
            c[i] = db.setting(&format!("color_{}", s.code())).ok().flatten().and_then(|v| parse_hex(&v));
        }
    }
}

/// Arbeitsplatz-Einstellungen: liegen lokal neben der Datenbank-Konfiguration, nicht in der Datenbank.
#[derive(Clone, PartialEq)]
pub struct Workplace {
    pub zoom: f32,
    pub dark: bool,
    pub start_tab: String,
    pub plan_days: i64,
    pub name: String,
}
impl Default for Workplace {
    fn default() -> Self {
        Workplace { zoom: 1.25, dark: false, start_tab: "plan".into(), plan_days: 21, name: String::new() }
    }
}
fn wp_path() -> std::path::PathBuf {
    let local = if cfg!(windows) { std::env::var("LOCALAPPDATA").ok() } else { std::env::var("XDG_CONFIG_HOME").ok().or_else(|| std::env::var("HOME").ok().map(|h| format!("{h}/.config"))) };
    match local {
        Some(p) => std::path::PathBuf::from(p).join("HoKesteral").join("arbeitsplatz.ini"),
        None => crate::paths::data_dir().join("arbeitsplatz.ini"),
    }
}
impl Workplace {
    pub fn load() -> Self {
        let mut w = Workplace::default();
        if let Ok(s) = std::fs::read_to_string(wp_path()) {
            for l in s.lines() {
                if let Some((k, v)) = l.split_once('=') {
                    let v = v.trim();
                    match k.trim() {
                        "zoom" => w.zoom = v.parse().unwrap_or(1.25_f32).clamp(0.7, 2.5),
                        "dark" => w.dark = v == "1",
                        "start_tab" => w.start_tab = v.into(),
                        "plan_days" => w.plan_days = v.parse().unwrap_or(21_i64).clamp(7, 62),
                        "name" => w.name = v.into(),
                        _ => {}
                    }
                }
            }
        }
        w
    }
    pub fn save(&self) -> std::io::Result<()> {
        let p = wp_path();
        if let Some(d) = p.parent() {
            std::fs::create_dir_all(d)?;
        }
        std::fs::write(p, format!("zoom={}\ndark={}\nstart_tab={}\nplan_days={}\nname={}\n", self.zoom, self.dark as u8, self.start_tab, self.plan_days, self.name.replace('\n', " ")))
    }
    pub fn tab(&self) -> Tab {
        match self.start_tab.as_str() {
            "dashboard" => Tab::Dashboard,
            "reservations" => Tab::Reservations,
            "guests" => Tab::Guests,
            "housekeeping" => Tab::Housekeeping,
            "availability" => Tab::Availability,
            _ => Tab::Plan,
        }
    }
    pub fn apply(&self, ctx: &egui::Context) {
        ctx.set_zoom_factor(self.zoom);
        ctx.set_theme(if self.dark { egui::Theme::Dark } else { egui::Theme::Light });
    }
}

const START_TABS: [(&str, &str); 6] = [("plan", "Zimmerplan"), ("dashboard", "Übersicht"), ("reservations", "Reservierungen"), ("guests", "Gäste"), ("housekeeping", "Housekeeping"), ("availability", "Verfügbarkeit")];

impl App {
    pub fn prefs_section(&mut self, ui: &mut egui::Ui) {
        ui.strong("Dokumente");
        let mut h = self.hotel.clone();
        ui.horizontal(|ui| {
            ui.label("Rechnungslayout");
            for (k, l) in [("", "Standard (brutto)"), ("netto", "mit Nettopreisen"), ("kompakt", "kompakt")] {
                ui.selectable_value(&mut h.invoice_layout, k.to_string(), l);
            }
        });
        ui.horizontal(|ui| {
            ui.label("Sprache für Rechnung");
            ui.selectable_value(&mut h.doc_lang, String::new(), "Deutsch");
            ui.selectable_value(&mut h.doc_lang, "en".to_string(), "Englisch");
        });
        if h != self.hotel && h.is_configured() {
            let res = self.db.save_hotel(&h);
            if self.report(res).is_some() {
                self.hotel = h;
            }
        }
        ui.label("Zusätzliche Druckkopien je Finanzweg (mit Vermerk „Kopie“):");
        ui.horizontal_wrapped(|ui| {
            for m in self.db.pay_methods().unwrap_or_default() {
                let key = format!("copies_{}", m.name);
                let mut n: i64 = self.db.setting(&key).ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(0);
                ui.label(&m.name);
                if ui.add(egui::DragValue::new(&mut n).range(0..=5)).changed() {
                    let _ = self.db.set_setting(&key, &n.to_string());
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Prozent der Beherbergungsabgabe auf Logis");
            let mut p = self.db.lodging_tax_pct().ok().flatten().unwrap_or(0.0);
            if ui.add(egui::DragValue::new(&mut p).range(0.0..=20.0).speed(0.1).suffix(" %")).changed() {
                let _ = self.db.set_lodging_tax_pct(p);
            }
        });
        let (mut rm, mut ro) = self.db.codes_required().unwrap_or((false, false));
        ui.horizontal(|ui| {
            let a = ui.checkbox(&mut rm, "Marktsegment ist Pflicht").changed();
            let b = ui.checkbox(&mut ro, "Herkunftscode ist Pflicht").changed();
            if a || b {
                let _ = self.db.set_codes_required(rm, ro);
            }
        });
        ui.separator();
        ui.strong("Statusfarben im Zimmerplan");
        egui::Grid::new("colors").num_columns(3).show(ui, |ui| {
            for s in STATUSES {
                ui.label(s.label());
                let mut c = crate::status_color(s);
                if ui.color_edit_button_srgba(&mut c).changed() {
                    let _ = self.db.set_setting(&format!("color_{}", s.code()), &hex(c));
                    load_colors(&self.db);
                }
                if custom_color(s).is_some() && ui.small_button("Standard").clicked() {
                    let _ = self.db.set_setting(&format!("color_{}", s.code()), "");
                    load_colors(&self.db);
                }
                ui.end_row();
            }
        });
        ui.separator();
        ui.strong("Dieser Arbeitsplatz (nur auf diesem PC gespeichert)");
        let mut w = self.x.wp.clone();
        egui::Grid::new("wp").num_columns(2).show(ui, |ui| {
            ui.label("Name des Arbeitsplatzes");
            ui.text_edit_singleline(&mut w.name);
            ui.end_row();
            ui.label("Schriftgröße / Zoom");
            ui.add(egui::Slider::new(&mut w.zoom, 0.8..=2.2).step_by(0.05));
            ui.end_row();
            ui.label("Darstellung");
            ui.horizontal(|ui| {
                ui.selectable_value(&mut w.dark, true, "Dunkel");
                ui.selectable_value(&mut w.dark, false, "Hell");
            });
            ui.end_row();
            ui.label("Startansicht");
            egui::ComboBox::from_id_salt("wp_tab").selected_text(START_TABS.iter().find(|t| t.0 == w.start_tab).map(|t| t.1).unwrap_or("Zimmerplan")).show_ui(ui, |ui| {
                for (k, l) in START_TABS {
                    ui.selectable_value(&mut w.start_tab, k.to_string(), l);
                }
            });
            ui.end_row();
            ui.label("Tage im Zimmerplan");
            ui.add(egui::DragValue::new(&mut w.plan_days).range(7..=62));
            ui.end_row();
        });
        if w != self.x.wp {
            if w.zoom != self.x.wp.zoom || w.dark != self.x.wp.dark {
                w.apply(ui.ctx());
            }
            if let Err(e) = w.save() {
                self.err(&format!("Arbeitsplatz-Einstellungen nicht gespeichert: {e}"));
            }
            self.x.wp = w;
        }
    }

    /// Bestandteile eines Paketartikels bearbeiten.
    pub fn package_editor(&mut self, ui: &mut egui::Ui, arts: &[Article]) {
        let pid = self.x.art.id;
        if pid == 0 {
            ui.small("Business-Paket: Artikel speichern, dann „Bearbeiten“ und hier Einzelartikel mit Anteil zuordnen.");
            return;
        }
        let parts = self.db.article_parts(pid).unwrap_or_default();
        ui.label(format!("Bestandteile von „{}“ (Paketpreis wird anteilig mit der MwSt der Einzelartikel gebucht):", self.x.art.name));
        for (part, share) in &parts {
            ui.horizontal(|ui| {
                ui.label(format!("{} – Anteil {}", arts.iter().find(|a| a.id == *part).map(|a| a.name.clone()).unwrap_or_default(), euro(*share)));
                if ui.small_button("×").clicked() {
                    let _ = self.db.set_article_part(pid, *part, 0);
                }
            });
        }
        ui.horizontal(|ui| {
            let cur = arts.iter().find(|a| a.id == self.x.pkg_part).map(|a| a.name.clone()).unwrap_or_else(|| "Einzelartikel…".into());
            egui::ComboBox::from_id_salt("pkg_part").selected_text(cur).show_ui(ui, |ui| {
                for a in arts.iter().filter(|a| a.id != pid) {
                    ui.selectable_value(&mut self.x.pkg_part, a.id, format!("{} ({} %)", a.name, a.vat));
                }
            });
            ui.add(egui::TextEdit::singleline(&mut self.x.pkg_share).hint_text("Anteil €").desired_width(60.0));
            if ui.button("Hinzufügen").clicked() {
                match parse_euro(&self.x.pkg_share) {
                    Some(c) if self.x.pkg_part != 0 => {
                        let res = self.db.set_article_part(pid, self.x.pkg_part, c);
                        if self.report(res).is_some() {
                            self.x.pkg_share.clear();
                        }
                    }
                    _ => self.err("Einzelartikel und Anteil angeben"),
                }
            }
        });
    }

    pub fn campaigns_section(&mut self, ui: &mut egui::Ui) {
        for c in self.db.campaigns().unwrap_or_default() {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{} · {} – {} · {} · {} · erreicht {} · Buchungen {}", c.name, date_de(c.start), date_de(c.end), c.channel, c.status, c.reached, c.bookings));
                if ui.small_button("Bearbeiten").clicked() {
                    self.x.camp = c.clone();
                }
                if ui.small_button("Löschen").clicked() {
                    let _ = self.db.delete_campaign(c.id);
                }
            });
        }
        let c = &mut self.x.camp;
        if c.start == chrono::NaiveDate::default() {
            c.start = self.today;
            c.end = self.today + chrono::Duration::days(30);
            c.status = "geplant".into();
        }
        egui::Grid::new("camp").num_columns(2).show(ui, |ui| {
            ui.label("Aktion");
            ui.text_edit_singleline(&mut c.name);
            ui.end_row();
            ui.label("Zeitraum");
            ui.horizontal(|ui| {
                date_button(ui, "camp_s", &mut c.start);
                date_button(ui, "camp_e", &mut c.end);
            });
            ui.end_row();
            ui.label("Kanal (Herkunftscode)");
            ui.text_edit_singleline(&mut c.channel);
            ui.end_row();
            ui.label("Zielgruppe");
            ui.text_edit_singleline(&mut c.target);
            ui.end_row();
            ui.label("Status");
            ui.horizontal(|ui| {
                for s in ["geplant", "läuft", "abgeschlossen"] {
                    ui.selectable_value(&mut c.status, s.to_string(), s);
                }
            });
            ui.end_row();
            ui.label("Erreichte Gäste");
            ui.add(egui::DragValue::new(&mut c.reached).range(0..=1_000_000));
            ui.end_row();
            ui.label("Notizen");
            ui.text_edit_multiline(&mut c.notes);
            ui.end_row();
        });
        ui.horizontal(|ui| {
            if ui.button(if self.x.camp.id == 0 { "Aktion anlegen" } else { "Speichern" }).clicked() {
                let mut c = self.x.camp.clone();
                if !c.channel.is_empty() {
                    c.bookings = self.db.campaign_bookings(&c, &c.channel).unwrap_or(0);
                }
                let res = self.db.save_campaign(&c);
                if self.report(res).is_some() {
                    self.x.camp = Campaign::default();
                    self.ok("Aktion gespeichert");
                }
            }
            if self.x.camp.id != 0 && ui.button("Neu").clicked() {
                self.x.camp = Campaign::default();
            }
        });
        ui.small("Buchungen = Reservierungen mit dem Kanal als Herkunftscode, Anreise ab Beginn bis 90 Tage nach Ende. Gäste für ein Mailing wählen Sie oben unter „Mailing-Selektion“ aus.");
        let _ = fmt_input;
    }
}

impl App {
    /// Schnellumschalter in der oberen Leiste: Hell/Dunkel und Schriftgröße.
    pub fn view_toggles(&mut self, ui: &mut egui::Ui) {
        let mut w = self.x.wp.clone();
        if ui.button(if w.dark { "Hell" } else { "Dunkel" }).on_hover_text("Helle oder dunkle Darstellung").clicked() {
            w.dark = !w.dark;
        }
        if ui.button("A−").on_hover_text("Schrift kleiner").clicked() {
            w.zoom = (w.zoom - 0.1).max(0.8);
        }
        if ui.button("A+").on_hover_text("Schrift größer").clicked() {
            w.zoom = (w.zoom + 0.1).min(2.2);
        }
        if w != self.x.wp {
            w.apply(ui.ctx());
            let _ = w.save();
            self.x.wp = w;
        }
    }

    pub fn owners_section(&mut self, ui: &mut egui::Ui) {
        let owners = self.db.owners().unwrap_or_default();
        for o in &owners {
            ui.horizontal(|ui| {
                ui.label(format!("{} · Anteil {} % · {}", o.name, o.share_pct, o.iban));
                if ui.small_button("Bearbeiten").clicked() {
                    self.x.owner = o.clone();
                }
                if ui.small_button("Abrechnung (PDF)").on_hover_text("Zeitraum wie unter Berichte eingestellt").clicked() {
                    let res = self.db.owner_statement(o.id, self.r.from, self.r.to);
                    if let Some((t, _)) = self.report(res) {
                        let bytes = pdf::table_pdf(&self.hotel, &t);
                        self.save_and_open(&format!("Eigentuemer-{}-{}-{}.pdf", o.id, self.r.from, self.r.to), bytes);
                    }
                }
                if ui.small_button("Löschen").clicked() {
                    let _ = self.db.delete_owner(o.id);
                }
            });
        }
        let o = &mut self.x.owner;
        if o.id == 0 && o.share_pct == 0.0 {
            o.share_pct = 70.0;
        }
        egui::Grid::new("owner").num_columns(2).show(ui, |ui| {
            ui.label("Name");
            ui.text_edit_singleline(&mut o.name);
            ui.end_row();
            ui.label("Anschrift");
            ui.text_edit_multiline(&mut o.address);
            ui.end_row();
            ui.label("E-Mail");
            ui.text_edit_singleline(&mut o.email);
            ui.end_row();
            ui.label("IBAN");
            ui.text_edit_singleline(&mut o.iban);
            ui.end_row();
            ui.label("Anteil am Netto-Logis");
            ui.add(egui::DragValue::new(&mut o.share_pct).range(0.0..=100.0).suffix(" %"));
            ui.end_row();
        });
        if ui.button(if self.x.owner.id == 0 { "Eigentümer anlegen" } else { "Speichern" }).clicked() {
            let res = self.db.save_owner(&self.x.owner);
            if self.report(res).is_some() {
                self.x.owner = Owner::default();
            }
        }
        if owners.is_empty() {
            return;
        }
        ui.separator();
        ui.label("Zimmer zuordnen:");
        egui::Grid::new("room_owner").num_columns(2).show(ui, |ui| {
            for room in self.rooms.clone() {
                ui.label(format!("Zimmer {}", room.number));
                let cur = self.db.room_owner(room.id).ok().flatten();
                let mut sel = cur;
                egui::ComboBox::from_id_salt(("ro", room.id)).selected_text(owners.iter().find(|o| Some(o.id) == sel).map(|o| o.name.clone()).unwrap_or_else(|| "Hotel".into())).show_ui(ui, |ui| {
                    ui.selectable_value(&mut sel, None, "Hotel");
                    for o in &owners {
                        ui.selectable_value(&mut sel, Some(o.id), &o.name);
                    }
                });
                if sel != cur {
                    let _ = self.db.set_room_owner(room.id, sel);
                }
                ui.end_row();
            }
        });
    }
}
