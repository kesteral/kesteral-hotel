//! Folio mit Rechnungsfenstern, Buchen-Maske (Artikel/Abteilung), Express-Rechnung, Umbuchen, Splitten, Nachlass,
//! Zahlungen (Finanzwege, Gutschein, Fremdwährung), Rechnungsanweisungen, Preisplaner, Zusatzleistungen,
//! Nachrichten, Korrespondenz und Historie. Dazu die erweiterten Felder im Reservierungsformular.

use crate::detail::ResForm;
use crate::paths::{fmt_input, parse_euro};
use crate::{date_button, App};
use chrono::NaiveDate;
use eframe::egui::{self, Color32, RichText};
use hokesteral_core::*;

#[derive(Default)]
pub(crate) struct FolioState {
    pub window: i64,
    pub selected: Vec<i64>,
    pub art: i64,
    pub qty: i64,
    pub dept: String,
    pub split: String,
    pub move_res: String,
    pub disc: String,
    pub method: String,
    pub voucher: String,
    pub currency: String,
    pub step_date: Option<NaiveDate>,
    pub step_rate: String,
    pub steps: Vec<(NaiveDate, i64)>,
    pub steps_for: i64,
    pub x_text: String,
    pub x_price: String,
    pub x_daily: bool,
    pub msg: String,
    pub recipient: Option<(i64, String)>,
    pub tpl: i64,
    pub debitor_days: String,
}

const KINDS: [(&str, &str); 6] =
    [("lodging", "Logis"), ("breakfast", "Frühstück"), ("citytax", "Kurtaxe"), ("lodgingtax", "Beherbergungsabgabe"), ("package", "Zusatzleistungen"), ("extra", "Sonstiges")];

impl App {
    pub fn folio_section(&mut self, ui: &mut egui::Ui, r: &Reservation) {
        if self.x.f.window == 0 {
            self.x.f.window = 1;
            self.x.f.qty = 1;
            self.x.f.method = "Bar".into();
            self.x.f.currency = "EUR".into();
            self.x.f.debitor_days = "14".into();
        }
        if let Some(rid) = r.room_id {
            for (a, b, kind) in self.db.room_links().unwrap_or_default() {
                let other = if a == rid { b } else if b == rid { a } else { continue };
                let free = self.db.room_free(other, r.arrival, r.departure, None).unwrap_or(false);
                ui.horizontal(|ui| {
                    ui.small(format!("{kind}: Zimmer {} ({})", self.room_no(Some(other)), if free { "frei" } else { "belegt" }));
                    if free && r.status.is_open() && ui.small_button("dazubuchen").on_hover_text("gleicher Gast, gleicher Zeitraum").clicked() {
                        let cat = self.rooms.iter().find(|x| x.id == other).map(|x| x.category_id).unwrap_or(r.category_id);
                        let mut n = NewReservation::from(r);
                        n.room_id = Some(other);
                        n.category_id = cat;
                        let res = self.db.create_reservation(&n);
                        if self.report(res).is_some() {
                            self.ok("Verbindungszimmer dazugebucht");
                        }
                    }
                });
            }
        }
        if !r.checkin_note.is_empty() {
            ui.colored_label(Color32::from_rgb(230, 160, 60), format!("Check-in-Notiz: {}", r.checkin_note));
        }
        if !r.checkout_note.is_empty() && r.status == Status::CheckedIn {
            ui.colored_label(Color32::from_rgb(230, 160, 60), format!("Check-out-Notiz: {}", r.checkout_note));
        }
        for m in self.db.messages(Some(r.id), true).unwrap_or_default() {
            ui.horizontal(|ui| {
                ui.colored_label(Color32::from_rgb(120, 170, 255), format!("Nachricht {}: {}", m.created, m.text));
                if ui.small_button("erledigt").clicked() {
                    let _ = self.db.set_message_done(m.id, true);
                }
            });
        }
        ui.separator();
        let all = self.db.postings(r.id).unwrap_or_default();
        let invs = self.db.invoices(r.id).unwrap_or_default();
        ui.horizontal(|ui| {
            ui.strong("Folio");
            for w in 1..=3 {
                let t = totals(&all.iter().filter(|p| p.window == w).cloned().collect::<Vec<_>>());
                let any = all.iter().any(|p| p.window == w);
                let label = if any { format!("Fenster {w} ({})", euro(t.open)) } else { format!("Fenster {w}") };
                if ui.selectable_label(self.x.f.window == w, label).clicked() {
                    self.x.f.window = w;
                    self.x.f.selected.clear();
                }
            }
        });
        let w = self.x.f.window;
        let recip = self.db.recipient_text(r.id, w).unwrap_or_default();
        ui.small(format!("Rechnung an: {}", recip.replace('\n', ", ")));
        let postings: Vec<Posting> = all.iter().filter(|p| p.window == w).cloned().collect();
        if postings.is_empty() {
            ui.label("Keine Buchungen in diesem Fenster.");
        }
        let closed = r.status == Status::CheckedOut;
        let mut reverse = None;
        let mut mv: Option<(i64, i64)> = None;
        let mut split = None;
        egui::Grid::new("folio").striped(true).num_columns(6).show(ui, |ui| {
            for p in &postings {
                let open = p.invoice_id.is_none() && p.kind != "payment";
                if open && !closed {
                    let mut on = self.x.f.selected.contains(&p.id);
                    if ui.checkbox(&mut on, "").on_hover_text("für Express-Rechnung auswählen").changed() {
                        if on { self.x.f.selected.push(p.id) } else { self.x.f.selected.retain(|x| *x != p.id) }
                    }
                } else {
                    ui.label("");
                }
                ui.label(p.date.format("%d.%m.").to_string());
                let mut t = format!("{} {}×", p.text, p.qty);
                if !p.extra_text.is_empty() {
                    t += &format!(" · {}", p.extra_text);
                }
                ui.label(t);
                ui.label(euro(p.total_cents()));
                if p.invoice_id.is_some() {
                    ui.weak("fest");
                } else if open && !p.text.starts_with("Storno:") && !closed {
                    ui.horizontal(|ui| {
                        if ui.small_button("Storno").clicked() {
                            reverse = Some(p.id);
                        }
                        for to in (1..=3).filter(|x| *x != w) {
                            if ui.small_button(format!("→{to}")).on_hover_text(format!("in Fenster {to} umbuchen")).clicked() {
                                mv = Some((p.id, to));
                            }
                        }
                        if ui.small_button("teilen").on_hover_text("Teilbetrag (Feld unten) in Fenster 2 abspalten").clicked() {
                            split = Some(p.id);
                        }
                    });
                } else {
                    ui.label("");
                }
                ui.end_row();
            }
        });
        if let Some(pid) = reverse {
            let reason = self.storno_reason.clone();
            let res = self.db.reverse_posting(pid, &reason);
            if self.report(res).is_some() {
                self.storno_reason.clear();
            }
        }
        if let Some((pid, to)) = mv {
            let res = self.db.move_posting(pid, r.id, to);
            self.report(res);
        }
        if let Some(pid) = split {
            match parse_euro(&self.x.f.split) {
                Some(c) => {
                    let res = self.db.split_posting(pid, c, if w == 2 { 1 } else { 2 });
                    self.report(res);
                }
                None => self.err("Bitte Teilbetrag eingeben"),
            }
        }
        let t = totals(&postings);
        ui.horizontal_wrapped(|ui| {
            ui.label(format!("Leistungen {} · Zahlungen {}", euro(t.charges), euro(t.payments)));
            ui.strong(format!("Offen {}", euro(t.open)));
        });
        for l in &t.vat_lines {
            if l.rate == 0 {
                ui.small(format!("nicht steuerbar: {}", euro(l.gross)));
            } else {
                ui.small(format!("davon {} % MwSt: {} (netto {})", l.rate, euro(l.vat), euro(l.net)));
            }
        }
        if !closed && r.status != Status::Cancelled {
            ui.horizontal_wrapped(|ui| {
                ui.label("Stornogrund");
                ui.add(egui::TextEdit::singleline(&mut self.storno_reason).desired_width(110.0));
                ui.label("Teilbetrag");
                ui.add(egui::TextEdit::singleline(&mut self.x.f.split).desired_width(55.0));
                if ui.button("Umbuchen auf Res.-Nr.").clicked() {
                    match self.x.f.move_res.trim().parse::<i64>() {
                        Ok(to) if !self.x.f.selected.is_empty() => {
                            for pid in self.x.f.selected.clone() {
                                let res = self.db.move_posting(pid, to, 1);
                                self.report(res);
                            }
                            self.x.f.selected.clear();
                        }
                        _ => self.err("Positionen anhaken und Ziel-Reservierungsnummer eingeben"),
                    }
                }
                ui.add(egui::TextEdit::singleline(&mut self.x.f.move_res).desired_width(45.0));
            });
            self.booking_mask(ui, r);
            self.payment_row(ui, r, t.open);
            ui.horizontal_wrapped(|ui| {
                ui.label("Nachlass %");
                ui.add(egui::TextEdit::singleline(&mut self.x.f.disc).desired_width(40.0));
                if ui.button("gewähren").clicked() {
                    let p: f64 = self.x.f.disc.replace(',', ".").trim().parse().unwrap_or(0.0);
                    let res = self.db.add_discount(r.id, w, p, "Nachlass", self.today);
                    self.report(res);
                }
                if matches!(r.status, Status::CheckedIn) || r.status.is_open() {
                    let n = self.x.f.selected.len();
                    if ui.add_enabled(n > 0, egui::Button::new(format!("Express-Rechnung ({n})"))).clicked() {
                        let sel = std::mem::take(&mut self.x.f.selected);
                        let res = self.db.close_invoice_window(r.id, w, Some(&sel), true, self.today);
                        if let Some(inv) = self.report(res) {
                            self.ok(&format!("Express-Rechnung {} erstellt", inv.number));
                            self.open_invoice_pdf(&inv);
                        }
                    }
                }
                if r.status == Status::CheckedIn && ui.button(format!("Rechnung Fenster {w}")).clicked() {
                    let res = self.db.close_invoice_window(r.id, w, None, false, self.today);
                    if let Some(inv) = self.report(res) {
                        self.open_invoice_pdf(&inv);
                    }
                }
            });
        }
        self.invoices_section(ui, &invs);
        self.res_more(ui, r);
    }

    fn open_invoice_pdf(&mut self, inv: &Invoice) {
        let Some(rid) = inv.reservation_id else { return };
        let Some(r) = self.db.reservation(rid).ok().flatten() else { return };
        let g = self.db.guest(r.guest_id).ok().flatten().unwrap_or_default();
        let lines = self.db.invoice_lines(inv.id).unwrap_or_default();
        let orig = inv.credit_for.and_then(|id| self.db.invoice(id).ok().flatten()).map(|i| i.number);
        let room = self.room_no(r.room_id);
        let methods: Vec<String> = self.db.postings(rid).unwrap_or_default().into_iter().filter(|p| p.kind == "payment" && p.invoice_id == Some(inv.id)).map(|p| p.text).collect();
        let copies = self
            .db
            .pay_methods()
            .unwrap_or_default()
            .iter()
            .filter(|m| methods.iter().any(|t| t.contains(&m.name)))
            .filter_map(|m| self.db.setting(&format!("copies_{}", m.name)).ok().flatten().and_then(|v| v.parse::<usize>().ok()))
            .max()
            .unwrap_or(0);
        let bytes = pdf::invoice_pdf_copies(&self.hotel, &g, &r, &room, inv, orig.as_deref(), &lines, copies);
        self.save_and_open(&format!("{}.pdf", inv.number), bytes);
        if let Some(path) = crate::paths::docs_dir().join(format!("{}.pdf", inv.number)).to_str() {
            let _ = self.db.add_correspondence(Some(r.guest_id), Some(rid), "Rechnung", &inv.number, "", path);
        }
        if let Ok(xml) = self.db.xrechnung(inv) {
            let _ = std::fs::write(crate::paths::docs_dir().join(format!("{}.xml", inv.number)), xml);
        }
    }

    fn booking_mask(&mut self, ui: &mut egui::Ui, r: &Reservation) {
        let arts = self.db.articles().unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label("Buchen:");
            let cur = arts.iter().find(|a| a.id == self.x.f.art).map(|a| a.name.clone()).unwrap_or_else(|| "Artikel…".into());
            egui::ComboBox::from_id_salt("f_art").selected_text(cur).width(130.0).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.x.f.art, 0, "freier Text");
                for a in &arts {
                    ui.selectable_value(&mut self.x.f.art, a.id, format!("{} {} {}", a.number, a.name, euro(a.price_cents)));
                }
            });
            ui.add(egui::DragValue::new(&mut self.x.f.qty).range(-99..=999).prefix("× "));
            if self.x.f.art == 0 {
                ui.add(egui::TextEdit::singleline(&mut self.extra_text).hint_text("Text").desired_width(110.0));
            }
            ui.add(egui::TextEdit::singleline(&mut self.extra_input).hint_text(if self.x.f.art == 0 { "€" } else { "Preis (leer = Artikel)" }).desired_width(70.0));
            if self.x.f.art == 0 {
                egui::ComboBox::from_id_salt("extravat").selected_text(format!("{} %", self.extra_vat)).width(55.0).show_ui(ui, |ui| {
                    for v in [VAT_STANDARD, VAT_FOOD, 0] {
                        ui.selectable_value(&mut self.extra_vat, v, format!("{v} %"));
                    }
                });
            }
            ui.add(egui::TextEdit::singleline(&mut self.x.f.dept).hint_text("Zusatztext").desired_width(90.0));
            if ui.button("Buchen").clicked() {
                let qty = if self.x.f.qty == 0 { 1 } else { self.x.f.qty };
                let w = Some(self.x.f.window);
                let res = if self.x.f.art != 0 {
                    let price = parse_euro(&self.extra_input);
                    self.db.book_article(r.id, self.today, self.x.f.art, qty, price, &self.x.f.dept.clone()).and_then(|id| {
                        // Artikelbuchungen gehen ins gewählte Fenster
                        self.db.move_posting(id, r.id, w.unwrap_or(1)).map(|_| id)
                    })
                } else {
                    match parse_euro(&self.extra_input) {
                        Some(c) if c != 0 => self.db.book(&PostingInput {
                            reservation_id: r.id,
                            date: self.today,
                            kind: "extra".into(),
                            text: self.extra_text.clone(),
                            qty,
                            unit_cents: c,
                            vat: self.extra_vat,
                            window: w,
                            extra_text: self.x.f.dept.clone(),
                            ..Default::default()
                        }),
                        _ => Err(Error::Invalid("Betrag fehlt".into())),
                    }
                };
                if self.report(res).is_some() {
                    self.extra_text.clear();
                    self.extra_input.clear();
                    self.x.f.dept.clear();
                    self.x.f.qty = 1;
                }
            }
        });
    }

    fn payment_row(&mut self, ui: &mut egui::Ui, r: &Reservation, open: i64) {
        let methods = self.db.pay_methods().unwrap_or_default();
        let currencies = self.db.currencies().unwrap_or_default();
        let kind = methods.iter().find(|m| m.name == self.x.f.method).map(|m| m.kind.clone()).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.label("Zahlung");
            ui.add(egui::TextEdit::singleline(&mut self.payment_input).hint_text("Betrag (− = Rückzahlung)").desired_width(90.0));
            if currencies.len() > 1 {
                egui::ComboBox::from_id_salt("f_cur").selected_text(self.x.f.currency.clone()).width(50.0).show_ui(ui, |ui| {
                    for c in &currencies {
                        ui.selectable_value(&mut self.x.f.currency, c.code.clone(), &c.code);
                    }
                });
            }
            egui::ComboBox::from_id_salt("paymethod").selected_text(self.x.f.method.clone()).width(110.0).show_ui(ui, |ui| {
                for m in &methods {
                    ui.selectable_value(&mut self.x.f.method, m.name.clone(), &m.name);
                }
            });
            if kind == "voucher" {
                ui.add(egui::TextEdit::singleline(&mut self.x.f.voucher).hint_text("Gutscheincode").desired_width(90.0));
            }
            if ui.button("Buchen").clicked() {
                let w = self.x.f.window;
                match parse_euro(&self.payment_input) {
                    Some(c) if c != 0 => {
                        let res = if kind == "voucher" {
                            self.db.redeem_voucher(&self.x.f.voucher.clone(), r.id, c, w, self.today).map(|_| 0)
                        } else if self.x.f.currency != "EUR" {
                            self.db.add_fx_payment(r.id, self.today, &self.x.f.method.clone(), &self.x.f.currency.clone(), c, w)
                        } else {
                            self.db.add_payment_window(r.id, self.today, &self.x.f.method.clone(), c, w)
                        };
                        if self.report(res).is_some() {
                            self.payment_input.clear();
                            self.ok("Zahlung gebucht");
                        }
                    }
                    _ => self.err("Ungültiger Betrag"),
                }
            }
            if open > 0 && ui.small_button(format!("offen {}", euro(open))).clicked() {
                self.payment_input = fmt_input(open);
            }
        });
    }

    fn invoices_section(&mut self, ui: &mut egui::Ui, invs: &[Invoice]) {
        if invs.is_empty() {
            return;
        }
        ui.separator();
        ui.strong("Rechnungen");
        for inv in invs {
            let cancelled = self.db.is_cancelled_invoice(inv.id).unwrap_or(false);
            ui.horizontal_wrapped(|ui| {
                ui.label(format!(
                    "{} · F{} · {} · {}{}{}",
                    inv.number,
                    inv.window,
                    date_de(inv.created),
                    euro(inv.total_cents),
                    if inv.express { " · Express" } else { "" },
                    if cancelled { " · storniert" } else { "" }
                ));
                if ui.small_button("PDF").clicked() {
                    self.open_invoice_pdf(inv);
                }
                if ui.small_button("E-Mail").on_hover_text("PDF per E-Mail an den Rechnungsempfänger").clicked() {
                    self.mail_invoice(inv);
                }
                if ui.small_button("Vorschau").clicked() {
                    self.invoice_view = self.db.invoice_text(inv).ok();
                }
                if ui.small_button("Netto").on_hover_text("Netto-Rechnung (Vorschau)").clicked() {
                    self.invoice_view = self.db.invoice_text_ex(inv, true).ok();
                }
                if inv.kind == InvoiceKind::Invoice && !cancelled {
                    if ui.small_button("Anschrift").on_hover_text("Empfänger korrigieren ohne Storno").clicked() {
                        self.x.f.recipient = Some((inv.id, inv.recipient.clone()));
                    }
                    if ui.small_button("Debitor").on_hover_text("auf Rechnung (Zahlungsziel in Tagen unten)").clicked() {
                        let days: i64 = self.x.f.debitor_days.trim().parse().unwrap_or(14);
                        let res = self.db.to_debitor(inv.id, days, self.today);
                        if self.report(res).is_some() {
                            self.ok("An Debitoren übergeben");
                        }
                    }
                    if ui.small_button("Stornieren").clicked() {
                        let res = self.db.cancel_invoice(inv.id, self.today);
                        if let Some(c) = self.report(res) {
                            self.ok(&format!("Gutschrift {} erstellt. Die Positionen sind wieder offen", c.number));
                            self.open_invoice_pdf(&c);
                        }
                    }
                }
            });
        }
        ui.horizontal(|ui| {
            ui.small("Zahlungsziel Debitor (Tage)");
            ui.add(egui::TextEdit::singleline(&mut self.x.f.debitor_days).desired_width(30.0));
        });
        if let Some((id, mut text)) = self.x.f.recipient.take() {
            ui.label("Neuer Rechnungsempfänger:");
            ui.add(egui::TextEdit::multiline(&mut text).desired_rows(4));
            let mut keep = true;
            ui.horizontal(|ui| {
                if ui.button("Übernehmen").clicked() {
                    let res = self.db.correct_invoice_address(id, &text, "");
                    if self.report(res).is_some() {
                        keep = false;
                        self.ok("Anschrift korrigiert");
                    }
                }
                if ui.button("Abbrechen").clicked() {
                    keep = false;
                }
            });
            if keep {
                self.x.f.recipient = Some((id, text));
            }
        }
    }

    /// Rechnungsanweisungen, Preisplaner, Zusatzleistungen, Nachrichten, Korrespondenz, Historie.
    fn res_more(&mut self, ui: &mut egui::Ui, r: &Reservation) {
        let editable = r.status.is_open() || r.status == Status::CheckedIn;
        egui::CollapsingHeader::new("Rechnungsfenster und Rechnungsanweisungen").show(ui, |ui| {
            let windows = self.db.billing_windows(r.id).unwrap_or_default();
            for w in 2..=3 {
                let mut gid = windows.iter().find(|b| b.window == w).and_then(|b| b.guest_id);
                let before = gid;
                self.guest_picker(ui, &format!("bw{w}_{}", r.id), &format!("Fenster {w} an"), &mut gid);
                if gid != before {
                    let res = self.db.set_billing_window(r.id, w, gid, "", "");
                    self.report(res);
                }
            }
            let rules = self.db.billing_rules(r.id).unwrap_or_default();
            egui::Grid::new("rules").show(ui, |ui| {
                for (k, label) in KINDS {
                    ui.label(label);
                    let cur = rules.iter().find(|x| x.0 == k).map(|x| x.1).unwrap_or(1);
                    for w in 1..=3 {
                        if ui.selectable_label(cur == w, format!("F{w}")).clicked() && cur != w {
                            let res = self.db.set_billing_rule(r.id, k, w);
                            self.report(res);
                        }
                    }
                    ui.end_row();
                }
            });
            ui.small("Neue Buchungen dieser Art landen automatisch im gewählten Fenster.");
        });
        if editable {
            egui::CollapsingHeader::new("Preisplaner (bis 10 Preisänderungen)").show(ui, |ui| {
                if self.x.f.steps_for != r.id {
                    self.x.f.steps = self.db.price_steps(r.id).unwrap_or_default().iter().map(|s| (s.from, s.rate_cents)).collect();
                    self.x.f.steps_for = r.id;
                    self.x.f.step_date = Some(r.arrival);
                }
                let mut del = None;
                for (i, (d, c)) in self.x.f.steps.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("ab {}: {}", date_de(*d), euro(*c)));
                        if ui.small_button("×").clicked() {
                            del = Some(i);
                        }
                    });
                }
                if let Some(i) = del {
                    self.x.f.steps.remove(i);
                }
                ui.horizontal(|ui| {
                    let mut d = self.x.f.step_date.unwrap_or(r.arrival);
                    date_button(ui, "step_d", &mut d);
                    self.x.f.step_date = Some(d);
                    ui.add(egui::TextEdit::singleline(&mut self.x.f.step_rate).hint_text("Preis").desired_width(60.0));
                    if ui.button("+").clicked() {
                        if let Some(c) = parse_euro(&self.x.f.step_rate) {
                            self.x.f.steps.push((d, c));
                            self.x.f.steps.sort();
                        }
                    }
                    if ui.button("Speichern").clicked() {
                        let res = self.db.set_price_steps(r.id, &self.x.f.steps.clone());
                        if self.report(res).is_some() {
                            self.ok("Preisplaner gespeichert");
                        }
                    }
                });
            });
            egui::CollapsingHeader::new("Zusatzleistungen (einmalig/täglich)").show(ui, |ui| {
                for x in self.db.res_extras(r.id).unwrap_or_default() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{} {} {} ({} %)", x.text, euro(x.unit_cents), if x.daily { "täglich" } else { "einmalig" }, x.vat));
                        if ui.small_button("×").clicked() {
                            let _ = self.db.delete_res_extra(x.id);
                        }
                    });
                }
                ui.horizontal_wrapped(|ui| {
                    ui.add(egui::TextEdit::singleline(&mut self.x.f.x_text).hint_text("z. B. Parkplatz, Halbpension").desired_width(130.0));
                    ui.add(egui::TextEdit::singleline(&mut self.x.f.x_price).hint_text("€").desired_width(55.0));
                    ui.checkbox(&mut self.x.f.x_daily, "täglich");
                    if ui.button("+").clicked() {
                        match parse_euro(&self.x.f.x_price) {
                            Some(c) => {
                                let vat = if self.x.f.x_text.to_lowercase().contains("pension") { VAT_FOOD } else { VAT_STANDARD };
                                let res = self.db.add_res_extra(&ResExtra {
                                    reservation_id: r.id,
                                    text: self.x.f.x_text.clone(),
                                    qty: 1,
                                    unit_cents: c,
                                    vat,
                                    daily: self.x.f.x_daily,
                                    ..Default::default()
                                });
                                if self.report(res).is_some() {
                                    self.x.f.x_text.clear();
                                    self.x.f.x_price.clear();
                                }
                            }
                            None => self.err("Preis fehlt"),
                        }
                    }
                });
                ui.small("Verpflegung bitte mit „Pension“ im Namen (7 %), sonst 19 %.");
            });
        }
        egui::CollapsingHeader::new("Nachricht, Korrespondenz, Historie").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.add(egui::TextEdit::singleline(&mut self.x.f.msg).hint_text("Nachricht für den Gast/das Zimmer").desired_width(200.0));
                if ui.button("Speichern").clicked() {
                    let res = self.db.add_message(Some(r.id), &self.x.f.msg.clone());
                    if self.report(res).is_some() {
                        self.x.f.msg.clear();
                    }
                }
            });
            let tpls = self.db.templates().unwrap_or_default();
            if tpls.is_empty() {
                let _ = self.db.ensure_default_templates();
            }
            ui.horizontal_wrapped(|ui| {
                let cur = tpls.iter().find(|t| t.id == self.x.f.tpl).map(|t| format!("{} [{}]", t.name, t.lang)).unwrap_or_else(|| "Vorlage wählen".into());
                egui::ComboBox::from_id_salt("tpl").selected_text(cur).show_ui(ui, |ui| {
                    for t in &tpls {
                        ui.selectable_value(&mut self.x.f.tpl, t.id, format!("{} [{}]", t.name, t.lang));
                    }
                });
                if let Some(t) = tpls.iter().find(|t| t.id == self.x.f.tpl) {
                    if ui.button("Brief/E-Mail erzeugen").clicked() {
                        if let Ok((subj, body)) = self.db.fill_template(t, r.id) {
                            let _ = self.db.add_correspondence(Some(r.guest_id), Some(r.id), "Brief/E-Mail", &subj, &body, "");
                            let mail = self.db.guest(r.guest_id).ok().flatten().map(|g| g.email).unwrap_or_default();
                            self.invoice_view = Some(format!("An: {mail}\nBetreff: {subj}\n\n{body}"));
                            if !mail.is_empty() {
                                let url = format!("mailto:{mail}?subject={}&body={}", enc(&subj), enc(&body));
                                let _ = crate::paths::open_path(std::path::Path::new(&url));
                            }
                        }
                    }
                }
            });
            for c in self.db.correspondences(None, Some(r.id)).unwrap_or_default().into_iter().take(10) {
                ui.small(format!("{} {} {}", c.ts, c.kind, c.subject));
            }
            ui.separator();
            for (ts, user, action, detail) in self.db.reservation_history(r.id).unwrap_or_default().into_iter().take(30) {
                ui.small(format!("{ts} {user} {action}: {detail}"));
            }
        });
    }

    /// Erweiterte Felder im Reservierungsformular.
    pub fn res_form_extra(&mut self, ui: &mut egui::Ui, n: &mut ResForm) {
        egui::CollapsingHeader::new(RichText::new("Weitere Angaben (Firma, Codes, Option, Notizen)").strong()).id_salt("res_extra").show(ui, |ui| {
            let mut b = n.ext.booker_id;
            self.guest_picker(ui, "booker", "Besteller/Firma (Rechnung 2)", &mut b);
            n.ext.booker_id = b;
            let pcs = self.db.price_codes().unwrap_or_default();
            let mcs = self.db.market_codes().unwrap_or_default();
            let ocs = self.db.origin_codes().unwrap_or_default();
            let allots: Vec<Allotment> = self.db.allotments().unwrap_or_default().into_iter().filter(|a| a.category_id == n.category_id).collect();
            egui::Grid::new("res_ext").num_columns(2).show(ui, |ui| {
                ui.label("Preiscode");
                egui::ComboBox::from_id_salt("pc").selected_text(n.ext.price_code.clone()).show_ui(ui, |ui| {
                    ui.selectable_value(&mut n.ext.price_code, String::new(), "–");
                    for p in &pcs {
                        if ui.selectable_label(n.ext.price_code == p.code, format!("{} {} {}", p.code, p.name, euro(p.price_cents))).clicked() {
                            n.ext.price_code = p.code.clone();
                            n.rate = fmt_input(p.price_cents);
                            n.rate_touched = true;
                            n.breakfast = p.breakfast;
                        }
                    }
                });
                ui.end_row();
                ui.label("Marktsegment");
                egui::ComboBox::from_id_salt("mc").selected_text(n.ext.market_code.clone()).show_ui(ui, |ui| {
                    ui.selectable_value(&mut n.ext.market_code, String::new(), "–");
                    for c in &mcs {
                        ui.selectable_value(&mut n.ext.market_code, c.code.clone(), format!("{} {}", c.code, c.name));
                    }
                });
                ui.end_row();
                ui.label("Herkunft");
                egui::ComboBox::from_id_salt("oc").selected_text(n.ext.origin_code.clone()).show_ui(ui, |ui| {
                    ui.selectable_value(&mut n.ext.origin_code, String::new(), "–");
                    for c in &ocs {
                        ui.selectable_value(&mut n.ext.origin_code, c.code.clone(), format!("{} {}", c.code, c.name));
                    }
                });
                ui.end_row();
                if !allots.is_empty() {
                    ui.label("Kontingent");
                    let cur = allots.iter().find(|a| Some(a.id) == n.ext.allotment_id).map(|a| a.name.clone()).unwrap_or_else(|| "–".into());
                    egui::ComboBox::from_id_salt("al").selected_text(cur).show_ui(ui, |ui| {
                        ui.selectable_value(&mut n.ext.allotment_id, None, "–");
                        for a in &allots {
                            ui.selectable_value(&mut n.ext.allotment_id, Some(a.id), &a.name);
                        }
                    });
                    ui.end_row();
                }
                ui.label("Option bis (TT.MM.JJJJ)");
                ui.text_edit_singleline(&mut n.option_text);
                ui.end_row();
                ui.label("Reservierungscode");
                ui.text_edit_singleline(&mut n.ext.res_code);
                ui.end_row();
                ui.label("Check-in-Notiz");
                ui.text_edit_singleline(&mut n.ext.checkin_note);
                ui.end_row();
                ui.label("Check-out-Notiz");
                ui.text_edit_singleline(&mut n.ext.checkout_note);
                ui.end_row();
                ui.label("Rechnungstext");
                ui.text_edit_singleline(&mut n.ext.invoice_text);
                ui.end_row();
            });
        });
    }
}

/// Prozent-Kodierung für mailto-Links.
fn enc(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}
