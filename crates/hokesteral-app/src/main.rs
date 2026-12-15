#![cfg_attr(all(not(debug_assertions), windows), windows_subsystem = "windows")]

mod detail;
mod folio;
mod help;
mod mail;
mod mobile;
mod prefs;
mod paths;
mod reports;
mod settings;
mod tabs;
mod views;

use chrono::{Datelike, Duration, Local, NaiveDate, Weekday};
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Sense, Stroke, Vec2};
use hokesteral_core::*;

#[derive(PartialEq, Clone, Copy)]
pub(crate) enum Tab {
    Dashboard,
    Plan,
    Availability,
    Reservations,
    Guests,
    Housekeeping,
    Reports,
    Lists,
    Groups,
    Cash,
    Office,
    Master,
    Settings,
}

pub(crate) struct CatRow {
    pub c: Category,
    pub price: String,
}
pub(crate) struct RoomRow {
    pub id: i64,
    pub number: String,
    pub category_id: i64,
    pub floor: i64,
}

pub(crate) struct App {
    pub db: Db,
    pub demo: bool,
    pub today: NaiveDate,
    pub tab: Tab,
    pub plan_start: NaiveDate,
    pub plan_days: i64,
    pub selected: Option<i64>,
    pub msg: Option<(bool, String)>,
    pub storno_reason: String,
    pub hotel: Hotel,
    pub rooms: Vec<Room>,
    pub cats: Vec<Category>,
    // Listen
    pub guest_filter: String,
    pub res_filter: String,
    pub show_closed: bool,
    // Fenster und Formulare
    pub edit_guest: Option<detail::GuestForm>,
    pub res_form: Option<detail::ResForm>,
    pub invoice_view: Option<String>,
    // Folio-Eingaben
    pub payment_input: String,
    pub user: Option<User>,
    pub extra_text: String,
    pub extra_input: String,
    pub extra_vat: i64,
    // Einstellungen
    pub s: settings::SettingsState,
    // Berichte
    pub r: reports::ReportState,
    // Weitere Reiter
    pub x: tabs::XState,
}

pub(crate) const WEEKDAYS: [&str; 7] = ["Mo", "Di", "Mi", "Do", "Fr", "Sa", "So"];
const WEEKDAYS_LONG: [&str; 7] = ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"];

pub(crate) fn status_color(s: Status) -> Color32 {
    if let Some(c) = prefs::custom_color(s) {
        return c;
    }
    match s {
        Status::Option => Color32::from_rgb(214, 160, 40),
        Status::Tentative => Color32::from_rgb(170, 120, 200),
        Status::NoShow => Color32::from_rgb(90, 60, 60),
        Status::Definite => Color32::from_rgb(200, 70, 70),
        Status::CheckedIn => Color32::from_rgb(70, 150, 90),
        Status::CheckedOut => Color32::from_rgb(110, 110, 120),
        Status::Cancelled => Color32::DARK_GRAY,
    }
}

/// egui_extras nutzt jiff, unser Kern chrono. Hier wird übersetzt.
pub(crate) fn date_button(ui: &mut egui::Ui, salt: &str, d: &mut NaiveDate) -> bool {
    let mut j = jiff::civil::date(d.year() as i16, d.month() as i8, d.day() as i8);
    let changed = ui.add(egui_extras::DatePickerButton::new(&mut j).id_salt(salt).format("%d.%m.%Y")).changed();
    if changed {
        if let Some(n) = NaiveDate::from_ymd_opt(j.year() as i32, j.month() as u32, j.day() as u32) {
            *d = n;
        }
    }
    changed
}

struct Fatal(String);
impl eframe::App for Fatal {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        ui.heading("HoKesteral kann nicht starten");
        ui.add_space(8.0);
        ui.label(&self.0);
        ui.add_space(8.0);
        ui.label(format!("Datenordner: {}", paths::data_dir().display()));
    }
}

fn make_app(demo: bool) -> Box<dyn eframe::App> {
    let opened = Db::open(&paths::db_path(demo).to_string_lossy()).map_err(|e| e.to_string()).and_then(|mut db| {
        if demo && db.is_empty().unwrap_or(false) {
            db.seed_demo(Local::now().date_naive()).map_err(|e| e.to_string())?;
        }
        Ok(db)
    });
    match opened {
        Ok(db) => Box::new(App::new(db, demo)),
        Err(e) => Box::new(Fatal(e)),
    }
}

fn run(demo: bool, renderer: eframe::Renderer) -> eframe::Result {
    let opts = eframe::NativeOptions {
        renderer,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([1280.0, 680.0])
            .with_min_inner_size([900.0, 520.0])
            .with_title(if demo { "HoKesteral [DEMO-DATEN, nur Entwicklung]" } else { "HoKesteral Hotelverwaltung" }),
        ..Default::default()
    };
    eframe::run_native(
        "HoKesteral",
        opts,
        Box::new(move |cc| {
            prefs::Workplace::load().apply(&cc.egui_ctx);
            Ok(make_app(demo))
        }),
    )
}

fn main() -> eframe::Result {
    let demo = std::env::args().any(|a| a == "--demo");
    // Windows: zuerst DirectX 12 (funktioniert auch ohne Grafiktreiber/in VMs), sonst OpenGL.
    #[cfg(windows)]
    {
        let first = if std::env::var("HOKESTERAL_RENDERER").is_ok_and(|v| v == "glow") { eframe::Renderer::Glow } else { eframe::Renderer::Wgpu };
        match run(demo, first) {
            Ok(()) => return Ok(()),
            Err(e) => eprintln!("Start mit {first:?} fehlgeschlagen ({e}), versuche OpenGL"),
        }
    }
    run(demo, eframe::Renderer::Glow)
}

impl App {
    fn new(db: Db, demo: bool) -> Self {
        let today = Local::now().date_naive();
        let mut a = App {
            db,
            demo,
            today,
            tab: Tab::Plan,
            plan_start: today - Duration::days(3),
            plan_days: 21,
            selected: None,
            msg: None,
            storno_reason: String::new(),
            hotel: Hotel::default(),
            rooms: vec![],
            cats: vec![],
            guest_filter: String::new(),
            res_filter: String::new(),
            show_closed: false,
            edit_guest: None,
            res_form: None,
            invoice_view: None,
            payment_input: String::new(),
            user: None,
            extra_text: String::new(),
            extra_input: String::new(),
            extra_vat: VAT_STANDARD,
            s: settings::SettingsState::default(),
            r: reports::ReportState::new(today),
            x: tabs::XState::new(today),
        };
        a.reload();
        prefs::load_colors(&a.db);
        if a.db.setting("mobile_on").ok().flatten().is_some_and(|v| v == "1") {
            a.start_mobile();
        }
        a.tab = a.x.wp.tab();
        a.plan_days = a.x.wp.plan_days;
        if a.needs_setup() {
            a.tab = Tab::Settings;
        } else if !demo {
            if let Some(f) = paths::auto_backup(&a.db, today, 14) {
                a.ok(&format!("Tägliches Backup angelegt: {}", f.display()));
            }
        }
        a
    }

    pub fn needs_setup(&self) -> bool {
        !self.hotel.is_configured() || self.cats.is_empty() || self.rooms.is_empty()
    }

    pub fn reload(&mut self) {
        self.hotel = self.db.hotel().unwrap_or_default();
        self.rooms = self.db.rooms().unwrap_or_default();
        self.cats = self.db.categories().unwrap_or_default();
        self.s.load(&self.hotel, &self.cats, &self.rooms);
    }

    pub fn report<T>(&mut self, r: Result<T>) -> Option<T> {
        match r {
            Ok(v) => Some(v),
            Err(e) => {
                self.msg = Some((true, e.to_string()));
                None
            }
        }
    }
    pub fn ok(&mut self, text: &str) {
        self.msg = Some((false, text.to_string()));
    }
    pub fn err(&mut self, text: &str) {
        self.msg = Some((true, text.to_string()));
    }

    pub fn guest_name(&self, id: i64) -> String {
        self.db.guest(id).ok().flatten().map(|g| g.display()).unwrap_or_else(|| "?".into())
    }
    pub fn room_no(&self, id: Option<i64>) -> String {
        id.and_then(|i| self.rooms.iter().find(|r| r.id == i)).map(|r| r.number.clone()).unwrap_or_else(|| "–".into())
    }
    pub fn cat_name(&self, id: i64) -> String {
        self.cats.iter().find(|c| c.id == id).map(|c| c.name.clone()).unwrap_or_default()
    }

    /// Öffnet eine erzeugte Datei im Standardprogramm und meldet das Ergebnis.
    pub fn save_and_open(&mut self, name: &str, bytes: Vec<u8>) {
        let path = paths::docs_dir().join(name);
        match std::fs::write(&path, bytes) {
            Ok(()) => match paths::open_path(&path) {
                Ok(()) => self.ok(&format!("Gespeichert: {}", path.display())),
                Err(e) => self.err(&format!("Gespeichert unter {}, konnte aber nicht geöffnet werden: {e}", path.display())),
            },
            Err(e) => self.err(&format!("Datei konnte nicht gespeichert werden: {e}")),
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, root: &mut egui::Ui, _frame: &mut eframe::Frame) {
        self.draw(root);
    }
}

impl App {
    /// Zeichnet das gesamte Fenster. Getrennt von `eframe::App::ui`, damit Tests ohne Fenster rendern können.
    fn draw(&mut self, root: &mut egui::Ui) {
        let ctx = root.ctx().clone();
        let ctx = &ctx;
        let today = Local::now().date_naive();
        if today != self.today {
            self.today = today;
        }
        if self.db.users_enabled().unwrap_or(false) && self.user.is_none() {
            egui::CentralPanel::default().show(root, |ui| self.login_screen(ui));
            return;
        }
        self.shortcuts(ctx);
        let setup = self.needs_setup();

        egui::Panel::top("top").show(root, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.heading(if self.hotel.is_configured() { self.hotel.name.clone() } else { "HoKesteral".into() });
                if self.demo {
                    ui.colored_label(Color32::from_rgb(230, 160, 60), "[DEMO]");
                }
                ui.separator();
                let tabs: &[(Tab, &str)] = if setup {
                    &[(Tab::Settings, "Einrichtung")]
                } else {
                    &[
                        (Tab::Dashboard, "Übersicht"),
                        (Tab::Plan, "Zimmerplan (F2)"),
                        (Tab::Availability, "Verfügbarkeit (F4)"),
                        (Tab::Reservations, "Reservierungen (F6)"),
                        (Tab::Guests, "Gäste (F3)"),
                        (Tab::Housekeeping, "Housekeeping"),
                        (Tab::Groups, "Gruppen"),
                        (Tab::Cash, "Kasse"),
                        (Tab::Office, "Büro"),
                        (Tab::Reports, "Berichte"),
                        (Tab::Lists, "Listen"),
                        (Tab::Master, "Stammdaten"),
                        (Tab::Settings, "Einstellungen"),
                    ]
                };
                let role = self.user.as_ref().map(|u| u.role).unwrap_or(Role::Supervisor);
                for (t, name) in tabs {
                    if crate::tabs::tab_allowed(role, *t) {
                        ui.selectable_value(&mut self.tab, *t, *name);
                    }
                }
                if !crate::tabs::tab_allowed(role, self.tab) {
                    self.tab = Tab::Housekeeping;
                }
                self.view_toggles(ui);
                if ui.small_button("Hilfe (F1)").clicked() {
                    self.x.help_open = true;
                }
                if let Some(u) = &self.user {
                    ui.label(format!("{} ({})", u.name, u.role.label()));
                    if ui.small_button("Abmelden").clicked() {
                        self.user = None;
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(format!("{}, {}", WEEKDAYS_LONG[self.today.weekday().num_days_from_monday() as usize], self.today.format("%d.%m.%Y")));
                });
            });
        });

        egui::Panel::bottom("status").show(root, |ui| match &self.msg {
            Some((true, m)) => {
                ui.colored_label(Color32::from_rgb(235, 100, 100), format!("Fehler: {m}"));
            }
            Some((false, m)) => {
                ui.colored_label(Color32::from_rgb(110, 200, 130), m.to_string());
            }
            None => {
                ui.label("Bereit");
            }
        });

        if !setup && self.selected.is_some() && matches!(self.tab, Tab::Plan | Tab::Reservations | Tab::Dashboard) {
            egui::Panel::right("detail").min_size(390.0).show(root, |ui| self.detail_panel(ui));
        }

        egui::CentralPanel::default().show(root, |ui| {
            if setup {
                self.settings_tab(ui);
                return;
            }
            match self.tab {
                Tab::Dashboard => self.dashboard(ui),
                Tab::Plan => self.plan(ui),
                Tab::Availability => self.availability(ui),
                Tab::Reservations => self.reservations(ui),
                Tab::Guests => self.guests(ui),
                Tab::Housekeeping => self.housekeeping(ui),
                Tab::Reports => self.reports_tab(ui),
                Tab::Lists => self.lists_tab(ui),
                Tab::Groups => self.groups_tab(ui),
                Tab::Cash => self.cash_tab(ui),
                Tab::Office => self.office_tab(ui),
                Tab::Master => self.master_tab(ui),
                Tab::Settings => self.settings_tab(ui),
            }
        });

        self.res_form_window(ctx);
        self.express_window(ctx);
        self.help_window(ctx);
        self.sign_window(ctx);
        self.guest_window(ctx);
        if let Some(text) = self.invoice_view.clone() {
            let mut open = true;
            egui::Window::new("Rechnungsvorschau").open(&mut open).default_width(660.0).show(ctx, |ui| {
                egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                    ui.add(egui::Label::new(egui::RichText::new(&text).monospace()));
                });
                if ui.button("In Zwischenablage kopieren").clicked() {
                    ctx.copy_text(text.clone());
                }
            });
            if !open {
                self.invoice_view = None;
            }
        }
    }
}

impl App {
    fn shortcuts(&mut self, ctx: &egui::Context) {
        if self.needs_setup() || ctx.egui_wants_keyboard_input() {
            return;
        }
        use egui::Key;
        let (f2, f3, f4, f6, new) =
            ctx.input(|i| (i.key_pressed(Key::F2), i.key_pressed(Key::F3), i.key_pressed(Key::F4), i.key_pressed(Key::F6), i.modifiers.command && i.key_pressed(Key::N)));
        if ctx.input(|i| i.key_pressed(Key::F1)) {
            self.x.help_open = true;
        }
        if f2 {
            self.tab = Tab::Plan;
        }
        if f3 {
            self.tab = Tab::Guests;
        }
        if f4 {
            self.tab = Tab::Availability;
        }
        if f6 {
            self.tab = Tab::Reservations;
        }
        if new {
            self.open_new_res(None, self.today);
        }
    }

    fn dashboard(&mut self, ui: &mut egui::Ui) {
        let (occ, total) = self.db.occupancy_on(self.today).unwrap_or((0, 0));
        let pct = if total > 0 { occ * 100 / total } else { 0 };
        ui.heading("Heute");
        ui.label(format!("Belegung: {occ} von {total} Zimmern ({pct} %)"));
        ui.add(egui::ProgressBar::new(occ as f32 / total.max(1) as f32).desired_width(360.0));
        match self.db.last_audit().ok().flatten() {
            Some(d) if d >= self.today - Duration::days(1) => ui.label(format!("Letzter Nachtabschluss: {}", date_de(d))),
            Some(d) => ui.colored_label(Color32::from_rgb(230, 160, 60), format!("Letzter Nachtabschluss: {}. Bitte unter Berichte durchführen", date_de(d))),
            None => ui.colored_label(Color32::from_rgb(230, 160, 60), "Noch kein Nachtabschluss durchgeführt (Berichte)"),
        };
        ui.add_space(10.0);
        let arr = self.db.arrivals_on(self.today).unwrap_or_default();
        let dep = self.db.departures_on(self.today).unwrap_or_default();
        let inhouse = self.db.inhouse().unwrap_or_default();
        ui.columns(3, |c| {
            c[0].heading(format!("Anreisen ({})", arr.len()));
            for r in &arr {
                let t = format!("{} · Zi {} · {} Nächte · {}", self.guest_name(r.guest_id), self.room_no(r.room_id), r.nights(), r.status.label());
                if c[0].link(t).clicked() {
                    self.selected = Some(r.id);
                }
            }
            c[1].heading(format!("Abreisen ({})", dep.len()));
            for r in &dep {
                let t = format!("{} · Zi {} · {}", self.guest_name(r.guest_id), self.room_no(r.room_id), r.status.label());
                if c[1].link(t).clicked() {
                    self.selected = Some(r.id);
                }
            }
            c[2].heading(format!("Im Haus ({})", inhouse.len()));
            for r in &inhouse {
                let t = format!("{} · Zi {} · bis {}", self.guest_name(r.guest_id), self.room_no(r.room_id), r.departure.format("%d.%m."));
                if c[2].link(t).clicked() {
                    self.selected = Some(r.id);
                }
            }
        });
    }

    fn plan(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("< Woche").clicked() {
                self.plan_start -= Duration::days(7);
            }
            if ui.button("Heute").clicked() {
                self.plan_start = self.today - Duration::days(3);
            }
            if ui.button("Woche >").clicked() {
                self.plan_start += Duration::days(7);
            }
            ui.separator();
            ui.label("Tage:");
            ui.selectable_value(&mut self.plan_days, 14, "14");
            ui.selectable_value(&mut self.plan_days, 21, "21");
            ui.selectable_value(&mut self.plan_days, 31, "31");
            if ui.button("Monat").on_hover_text("Monatsplan: ganzer Kalendermonat").clicked() {
                let first = self.plan_start.with_day(1).unwrap_or(self.plan_start);
                let next = if first.month() == 12 { NaiveDate::from_ymd_opt(first.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(first.year(), first.month() + 1, 1) }.unwrap_or(first);
                self.plan_start = first;
                self.plan_days = (next - first).num_days();
            }
            ui.separator();
            if ui.button("+ Neue Reservierung").clicked() {
                self.open_new_res(None, self.today);
            }
            if ui.button("Expressbuchung").on_hover_text("Laufkundschaft: Name eingeben, freies Zimmer heute, sofort einchecken").clicked() {
                self.x.express_open = true;
            }
            ui.checkbox(&mut self.x.show_company, "Firma statt Gast");
            ui.add(egui::TextEdit::singleline(&mut self.x.plan_search).hint_text("Suche im Plan").desired_width(110.0));
            ui.separator();
            for s in [Status::Option, Status::Definite, Status::CheckedIn, Status::CheckedOut] {
                ui.colored_label(status_color(s), format!("● {}", s.label()));
            }
        });
        let from = self.plan_start;
        let to = from + Duration::days(self.plan_days);
        let reservations = self.db.reservations_in_range(from, to).unwrap_or_default();

        // Reservierungen ohne Zimmer
        let unassigned: Vec<&Reservation> =
            reservations.iter().filter(|r| r.room_id.is_none() && matches!(r.status, Status::Option | Status::Definite)).collect();
        if !unassigned.is_empty() {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(Color32::from_rgb(230, 160, 60), format!("Ohne Zimmer ({}):", unassigned.len()));
                for r in &unassigned {
                    let t = format!("{} {}–{}", self.guest_name(r.guest_id), r.arrival.format("%d.%m."), r.departure.format("%d.%m."));
                    if ui.small_button(t).clicked() {
                        self.selected = Some(r.id);
                    }
                }
            });
        } else {
            ui.label("Klick auf freie Zelle: neue Reservierung · Klick auf Balken: Details · Balken ziehen: verschieben");
        }
        ui.separator();

        let (cw, rh, lw, hh) = (46.0_f32, 30.0_f32, 74.0_f32, 38.0_f32);
        let width = lw + cw * self.plan_days as f32;
        let height = hh + rh * self.rooms.len() as f32;
        let mut new_at: Option<(i64, NaiveDate)> = None;
        let mut pick: Option<i64> = None;
        let mut moved: Option<(i64, i64, i64)> = None;
        let selected = self.selected;
        let today = self.today;
        let plan_days = self.plan_days;
        egui::ScrollArea::both().auto_shrink([false, false]).show(ui, |ui| {
            let (resp, painter) = ui.allocate_painter(Vec2::new(width, height), Sense::click_and_drag());
            let o = resp.rect.min;
            let dx = |d: NaiveDate| o.x + lw + (d - from).num_days() as f32 * cw;
            let font = FontId::proportional(13.0);
            let vis = ui.visuals().clone();
            let grid = Stroke::new(0.5, vis.widgets.noninteractive.bg_stroke.color);
            for i in 0..plan_days {
                let day = from + Duration::days(i);
                let x = o.x + lw + i as f32 * cw;
                let r = Rect::from_min_size(Pos2::new(x, o.y), Vec2::new(cw, height));
                if matches!(day.weekday(), Weekday::Sat | Weekday::Sun) {
                    painter.rect_filled(r, 0.0, vis.faint_bg_color);
                }
                if day == today {
                    painter.rect_filled(r, 0.0, Color32::from_rgba_unmultiplied(80, 140, 255, 30));
                }
                painter.line_segment([Pos2::new(x, o.y), Pos2::new(x, o.y + height)], grid);
                painter.text(Pos2::new(x + cw / 2.0, o.y + 11.0), Align2::CENTER_CENTER, day.format("%d.%m").to_string(), font.clone(), vis.text_color());
                painter.text(Pos2::new(x + cw / 2.0, o.y + 27.0), Align2::CENTER_CENTER, WEEKDAYS[day.weekday().num_days_from_monday() as usize], FontId::proportional(11.0), vis.weak_text_color());
            }
            for (i, room) in self.rooms.iter().enumerate() {
                let y = o.y + hh + i as f32 * rh;
                painter.line_segment([Pos2::new(o.x, y), Pos2::new(o.x + width, y)], grid);
                let cat: String = self.cats.iter().find(|c| c.id == room.category_id).map(|c| c.name.chars().take(2).collect()).unwrap_or_default();
                let blocked = room.hk == Housekeeping::OutOfOrder;
                if blocked {
                    painter.rect_filled(Rect::from_min_size(Pos2::new(o.x + lw, y), Vec2::new(width - lw, rh)), 0.0, Color32::from_rgba_unmultiplied(120, 120, 120, 40));
                }
                let col = match (blocked, room.hk) {
                    (true, _) => Color32::GRAY,
                    (_, Housekeeping::Dirty) => Color32::from_rgb(230, 160, 60),
                    _ => vis.text_color(),
                };
                painter.text(Pos2::new(o.x + 6.0, y + rh / 2.0), Align2::LEFT_CENTER, format!("{}  {}", room.number, cat), font.clone(), col);
            }
            let mut bars: Vec<(Rect, i64)> = vec![];
            for r in &reservations {
                let Some(rid) = r.room_id else { continue };
                let Some(row) = self.rooms.iter().position(|x| x.id == rid) else { continue };
                let x0 = dx(r.arrival.max(from)) + if r.arrival >= from { cw * 0.5 } else { 0.0 };
                let x1 = dx(r.departure.min(to)) + if r.departure <= to { cw * 0.5 } else { 0.0 };
                let y = o.y + hh + row as f32 * rh;
                let rect = Rect::from_min_max(Pos2::new(x0 + 1.0, y + 3.0), Pos2::new(x1 - 1.0, y + rh - 3.0));
                painter.rect_filled(rect, 5.0, status_color(r.status));
                if selected == Some(r.id) {
                    painter.rect_stroke(rect, 5.0, Stroke::new(2.0, Color32::WHITE), egui::StrokeKind::Outside);
                }
                let name = self.plan_label(r);
                if !self.x.plan_search.is_empty() && name.to_lowercase().contains(&self.x.plan_search.to_lowercase()) {
                    painter.rect_stroke(rect, 5.0, Stroke::new(3.0, Color32::YELLOW), egui::StrokeKind::Outside);
                }
                painter.with_clip_rect(rect.shrink(2.0)).text(Pos2::new(rect.left() + 6.0, rect.center().y), Align2::LEFT_CENTER, name, FontId::proportional(12.5), Color32::WHITE);
                bars.push((rect, r.id));
            }
            if let Some(p) = resp.hover_pos() {
                if bars.iter().any(|(r, _)| r.contains(p)) {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
            }
            let drag_id = ui.make_persistent_id("plan_drag");
            if resp.drag_started() {
                if let Some(p) = resp.interact_pointer_pos() {
                    if let Some((_, id)) = bars.iter().find(|(r, _)| r.contains(p)) {
                        ui.data_mut(|d| d.insert_temp(drag_id, (*id, p)));
                    }
                }
            }
            if let Some((id, start)) = ui.data(|d| d.get_temp::<(i64, Pos2)>(drag_id)) {
                if let (Some(p), Some((rect, _))) = (resp.interact_pointer_pos().or(resp.hover_pos()), bars.iter().find(|(_, b)| *b == id)) {
                    let dd = ((p.x - start.x) / cw).round();
                    let dr = ((p.y - start.y) / rh).round();
                    painter.rect_stroke(rect.translate(Vec2::new(dd * cw, dr * rh)), 5.0, Stroke::new(2.0, Color32::YELLOW), egui::StrokeKind::Outside);
                    if resp.drag_stopped() {
                        ui.data_mut(|d| d.remove::<(i64, Pos2)>(drag_id));
                        if dd != 0.0 || dr != 0.0 {
                            moved = Some((id, dd as i64, dr as i64));
                        }
                    }
                }
                if !resp.dragged() && !resp.drag_stopped() {
                    ui.data_mut(|d| d.remove::<(i64, Pos2)>(drag_id));
                }
            }
            if resp.clicked() {
                if let Some(p) = resp.interact_pointer_pos() {
                    if let Some((_, id)) = bars.iter().find(|(r, _)| r.contains(p)) {
                        pick = Some(*id);
                    } else if p.x > o.x + lw && p.y > o.y + hh {
                        let col = ((p.x - o.x - lw) / cw) as i64;
                        let row = ((p.y - o.y - hh) / rh) as usize;
                        if let Some(room) = self.rooms.get(row) {
                            new_at = Some((room.id, from + Duration::days(col)));
                        }
                    }
                }
            }
        });
        if pick.is_some() {
            self.selected = pick;
        }
        if let Some((id, dd, dr)) = moved {
            if let Some(r) = self.db.reservation(id).ok().flatten() {
                let row = r.room_id.and_then(|rid| self.rooms.iter().position(|x| x.id == rid)).unwrap_or(0) as i64 + dr;
                if let Some(room) = self.rooms.get(row.max(0) as usize).cloned() {
                    let mut n = NewReservation::from(&r);
                    n.room_id = Some(room.id);
                    n.category_id = room.category_id;
                    n.arrival += Duration::days(dd);
                    n.departure += Duration::days(dd);
                    if r.status == Status::CheckedIn && dd != 0 {
                        self.err("Eingecheckte Gäste nur in ein anderes Zimmer verschieben, nicht im Datum");
                    } else {
                        let res = self.db.update_reservation(id, &n, self.today);
                        if self.report(res).is_some() {
                            self.ok(&format!("Verschoben: Zimmer {}, {} – {}", room.number, date_de(n.arrival), date_de(n.departure)));
                            self.selected = Some(id);
                        }
                    }
                }
            }
        }
        if let Some((room, day)) = new_at {
            self.open_new_res(Some(room), day);
        }
    }

    fn availability(&mut self, ui: &mut egui::Ui) {
        ui.horizontal(|ui| {
            ui.heading("Verfügbarkeit");
            if ui.button("< Woche").clicked() {
                self.plan_start -= Duration::days(7);
            }
            if ui.button("Heute").clicked() {
                self.plan_start = self.today;
            }
            if ui.button("Woche >").clicked() {
                self.plan_start += Duration::days(7);
            }
        });
        let from = self.plan_start;
        let days = 21;
        egui::ScrollArea::both().show(ui, |ui| {
            egui::Grid::new("avail").striped(true).spacing([6.0, 6.0]).show(ui, |ui| {
                ui.label("");
                for i in 0..days {
                    let d = from + Duration::days(i);
                    ui.vertical_centered(|ui| {
                        ui.label(d.format("%d.%m").to_string());
                        ui.small(WEEKDAYS[d.weekday().num_days_from_monday() as usize]);
                    });
                }
                ui.end_row();
                for c in &self.cats {
                    ui.strong(&c.name);
                    for i in 0..days {
                        let d = from + Duration::days(i);
                        let free = self.db.free_in_category(c.id, d, d + Duration::days(1), None).unwrap_or(0);
                        let col = if free <= 0 { Color32::from_rgb(235, 100, 100) } else if free == 1 { Color32::from_rgb(230, 160, 60) } else { Color32::from_rgb(110, 200, 130) };
                        ui.vertical_centered(|ui| {
                            ui.colored_label(col, free.to_string());
                        });
                    }
                    ui.end_row();
                }
                ui.strong("Belegung");
                for i in 0..days {
                    let d = from + Duration::days(i);
                    let (o, t) = self.db.occupancy_on(d).unwrap_or((0, 0));
                    let pct = if t > 0 { o * 100 / t } else { 0 };
                    let col = if pct >= 90 { Color32::from_rgb(235, 100, 100) } else if pct < 30 { Color32::from_rgb(120, 170, 255) } else { ui.visuals().text_color() };
                    ui.vertical_centered(|ui| {
                        ui.colored_label(col, format!("{pct}%")).on_hover_text(if pct >= 90 { "Enger Tag" } else if pct < 30 { "Schwacher Tag" } else { "" });
                    });
                }
                ui.end_row();
                ui.strong("Optionen");
                for i in 0..days {
                    let d = from + Duration::days(i);
                    let n = self.db.reservations_in_range(d, d + Duration::days(1)).unwrap_or_default().iter().filter(|r| matches!(r.status, Status::Option | Status::Tentative)).count();
                    ui.vertical_centered(|ui| {
                        ui.label(n.to_string());
                    });
                }
                ui.end_row();
                ui.strong("Veranstaltungen");
                for i in 0..days {
                    let d = from + Duration::days(i);
                    let n = self.db.events(d, d + Duration::days(1)).map(|v| v.len()).unwrap_or(0);
                    ui.vertical_centered(|ui| {
                        ui.label(if n > 0 { n.to_string() } else { String::new() });
                    });
                }
                ui.end_row();
            });
        });
        let pct: i64 = self.db.setting("online_pct").ok().flatten().and_then(|v| v.parse().ok()).unwrap_or(100);
        let mut p = pct;
        ui.horizontal(|ui| {
            ui.label("Anteil der Zimmer für Online-Kanäle");
            ui.add(egui::Slider::new(&mut p, 0..=100).suffix(" %"));
            ui.small("(Vorgabe für einen späteren Channelmanager)");
        });
        if p != pct {
            let _ = self.db.set_setting("online_pct", &p.to_string());
        }
        ui.small("Rot = enger Tag (≥ 90 %), Blau = schwacher Tag (< 30 %).");
    }

    fn plan_label(&self, r: &Reservation) -> String {
        if self.x.show_company {
            if let Some(b) = r.booker_id.and_then(|b| self.db.guest(b).ok().flatten()) {
                if !b.company.is_empty() {
                    return b.company;
                }
            }
            if let Some(g) = self.db.guest(r.guest_id).ok().flatten() {
                if !g.company.is_empty() {
                    return g.company;
                }
            }
        }
        self.guest_name(r.guest_id)
    }
}

#[cfg(test)]
mod ui_tests {
    use super::*;

    fn frames(app: &mut App, ctx: &egui::Context, n: usize) {
        for _ in 0..n {
            let mut out = ctx.run_ui(egui::RawInput::default(), |ui| app.draw(ui));
            out.textures_delta.clear();
        }
    }

    const TABS: [Tab; 13] = [
        Tab::Dashboard,
        Tab::Plan,
        Tab::Availability,
        Tab::Reservations,
        Tab::Guests,
        Tab::Housekeeping,
        Tab::Reports,
        Tab::Lists,
        Tab::Groups,
        Tab::Cash,
        Tab::Office,
        Tab::Master,
        Tab::Settings,
    ];

    #[test]
    fn empty_database_starts_in_setup_mode_without_demo_data() {
        let mut app = App::new(Db::open_memory().unwrap(), false);
        assert!(app.needs_setup());
        assert!(app.tab == Tab::Settings);
        assert!(app.db.is_empty().unwrap() && app.db.guests("").unwrap().is_empty(), "keine Demodaten");
        let ctx = egui::Context::default();
        frames(&mut app, &ctx, 3);

        app.db.save_hotel(&Hotel { name: "Haus am See".into(), ..Default::default() }).unwrap();
        app.reload();
        assert!(app.needs_setup(), "Kategorie und Zimmer fehlen noch");
        frames(&mut app, &ctx, 2);
        let c = app.db.add_category("DZ", 12000, 2).unwrap();
        app.db.add_room_range(1, 3, c, 1).unwrap();
        app.reload();
        assert!(!app.needs_setup());
        for t in TABS {
            app.tab = t;
            frames(&mut app, &ctx, 2);
        }
    }

    #[test]
    fn every_tab_dialog_and_detail_renders_with_demo_data() {
        let mut db = Db::open_memory().unwrap();
        db.seed_demo(Local::now().date_naive()).unwrap();
        let mut app = App::new(db, true);
        let ctx = egui::Context::default();
        let all = app.db.search_reservations("", true).unwrap();
        assert!(all.len() >= 5);
        for t in TABS {
            app.tab = t;
            frames(&mut app, &ctx, 2);
            for r in &all {
                app.selected = Some(r.id);
                if matches!(t, Tab::Plan | Tab::Reservations | Tab::Dashboard) {
                    frames(&mut app, &ctx, 1);
                }
            }
        }
        // Dialoge
        app.tab = Tab::Plan;
        app.open_new_res(None, app.today);
        frames(&mut app, &ctx, 2);
        let r = all.iter().find(|r| r.status == Status::CheckedIn).unwrap().clone();
        app.open_edit_res(&r);
        frames(&mut app, &ctx, 2);
        let g = app.db.guest(r.guest_id).unwrap().unwrap();
        app.edit_guest = Some(detail::GuestForm::new(g));
        frames(&mut app, &ctx, 2);
        app.invoice_view = Some("Test".into());
        app.x.express_open = true;
        app.x.help_open = true;
        app.x.sign = Some((r.id, vec![vec![(0.1, 0.1), (0.5, 0.5)]]));
        app.x.show_company = true;
        frames(&mut app, &ctx, 2);
        app.r.audit = Some((app.today, 1, vec!["Hinweis".into()]));
        app.tab = Tab::Reports;
        frames(&mut app, &ctx, 2);
        app.s.show_log = true;
        app.tab = Tab::Settings;
        frames(&mut app, &ctx, 2);
        assert!(app.msg.as_ref().map(|m| !m.0).unwrap_or(true), "kein Fehler beim Rendern: {:?}", app.msg);
    }

    #[test]
    fn login_gate_and_roles() {
        let mut db = Db::open_memory().unwrap();
        db.seed_demo(Local::now().date_naive()).unwrap();
        db.add_user("chef", "Chefin", Role::Supervisor, "sehrgeheim").unwrap();
        db.add_user("hk", "Hausdame", Role::Housekeeping, "geheim123").unwrap();
        let mut app = App::new(db, true);
        let ctx = egui::Context::default();
        frames(&mut app, &ctx, 2);
        assert!(app.user.is_none());
        app.user = Some(app.db.login("hk", "geheim123").unwrap());
        app.tab = Tab::Cash;
        frames(&mut app, &ctx, 2);
        assert!(app.tab == Tab::Housekeeping, "Hausdame darf nicht in die Kasse");
    }

    #[test]
    fn new_reservation_opens_only_after_setup() {
        let mut app = App::new(Db::open_memory().unwrap(), false);
        app.open_new_res(None, app.today);
        assert!(app.res_form.is_none());
    }
}
