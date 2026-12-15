//! Expressbuchung und eingebaute Hilfe mit Suche.

use crate::App;
use chrono::Duration;
use eframe::egui;
use hokesteral_core::*;

const HELP: &[(&str, &str)] = &[
    ("Erste Schritte", "Unter Einstellungen Hotelname, Anschrift, Kategorien und Zimmer anlegen. Danach sind alle Reiter freigeschaltet. Ein Backup entsteht täglich automatisch im Datenordner (Unterordner Backups)."),
    ("Zimmerplan (F2)", "Klick auf eine freie Zelle legt eine Reservierung an, Klick auf einen Balken öffnet die Details rechts. „Monat“ zeigt den ganzen Kalendermonat. Die Suche hebt passende Balken gelb hervor. „Firma statt Gast“ zeigt den Firmennamen."),
    ("Expressbuchung", "Für Laufkundschaft: Name eingeben. HoKesteral sucht ein freies, sauberes Zimmer für eine Nacht, legt Gast und Reservierung an und checkt sofort ein."),
    ("Reservierung", "Status Option (mit Optionsdatum), Tentativ und Definitiv belegen Kapazität. No-Show und Storno geben das Zimmer frei. Unter „Weitere Angaben“: Besteller/Firma (Rechnung 2 geht automatisch an die Firma), Preiscode, Marktsegment, Herkunft, Kontingent, Reservierungscode, Check-in- und Check-out-Notiz, Rechnungstext."),
    ("Folio und Rechnungsfenster", "Jede Reservierung hat drei Rechnungsfenster mit eigenem Empfänger. Rechnungsanweisungen legen fest, welche Buchungsarten automatisch in welches Fenster laufen. Positionen lassen sich mit →2/→3 umbuchen, teilen (Teilbetrag) oder auf eine andere Reservierung umbuchen. Haken + „Express-Rechnung“ rechnet nur die gewählten Positionen ab, beliebig oft, auch vor der Anreise (Vorausrechnung)."),
    ("Storno", "Buchungen werden nie gelöscht, sondern gegengebucht. Ein Stornogrund ist Pflicht. Rechnungen werden per Gutschrift storniert, die Positionen sind danach wieder offen."),
    ("Zahlungen", "Finanzwege unter Stammdaten. Gutscheine: Finanzweg Gutschein wählen und Code eingeben. Fremdwährung: Währung wählen, Betrag in Fremdwährung eingeben. Debitor: an der Rechnung „Debitor“ klicken, der offene Posten erscheint unter Kasse."),
    ("Tagesabschluss", "Unter Berichte. Zeigt nicht eingecheckte Anreisen (Einchecken, No-Show, Storno), überfällige Abreisen (um eine Nacht verlängern) und abgelaufene Optionen. Nach Bestätigung werden die Nächte gebucht, das Hoteldatum rückt weiter, eine Datensicherung wird angelegt und der Stapel „nach Abschluss“ gedruckt."),
    ("Listen", "Über 50 Listen und Statistiken, mit Favoriten, CSV (Excel) und PDF. Berichte können in die Stapel „vor“ und „nach“ dem Tagesabschluss aufgenommen werden."),
    ("Gruppen", "Gruppe anlegen, Kontakt wählen, speichern, dann Zimmer anlegen. Zimmer automatisch zuteilen, Gruppen-Check-in, Gruppenrechnung (alle Mitglieder auf eine Rechnung), Gruppenstorno."),
    ("Kasse", "Kassenbuch mit Einlage/Entnahme, Abschluss mit gezähltem Bestand und Kassenbericht. Barzahlungen im Folio landen automatisch im Kassenbuch. Passantenverkauf ohne Zimmer. Gutscheine verkaufen und prüfen. Debitoren mit Zahlungserinnerung."),
    ("Büro", "Übergabebuch, Nachrichten, Termine mit Erinnerung, Geburtstage, Briefvorlagen (Deutsch/Englisch) mit Platzhaltern, Mailing-Selektion mit CSV-Export und Datenschutz-Werkzeuge."),
    ("Datenschutz", "Einwilligungen werden mit Zeit und Mitarbeiter protokolliert. Im Gäste-Fenster: Auskunft (Art. 15 DSGVO) und Anonymisieren. Im Büro: Löschfrist für alte Adressen und Bereinigung von Adressleichen. Rechnungen bleiben wegen der Aufbewahrungspflicht erhalten."),
    ("Meldeschein", "Seit 2025 nur für ausländische Gäste Pflicht. Im Reservierungsdetail als PDF oder digital mit Unterschrift auf dem Bildschirm."),
    ("Benutzer", "Unter Stammdaten. Der erste Benutzer muss Supervisor sein; ab dann ist die Anmeldung Pflicht. Rollen: Supervisor (alles), Leitung, Rezeption (kein Manager, keine Stammdaten), Hausdame/Aushilfe (nur Housekeeping)."),
    ("Exporte", "Unter Berichte: DATEV-Buchungsstapel und E-Rechnungen (CII-XML). Zu jeder erzeugten Rechnungs-PDF wird die E-Rechnung im Dokumentordner abgelegt. Beide Formate bitte vor Nutzung mit dem Steuerbüro prüfen."),
    ("Darstellung und Schriftgröße", "Oben rechts: „Hell“/„Dunkel“ schaltet die Darstellung um, „A+“ und „A−“ ändern die Schriftgröße. Die Einstellung gilt für diesen PC und bleibt gespeichert. Weitere Einstellungen unter Stammdaten → Dokumente, Farben, Arbeitsplatz."),
    ("Eigentümer", "Unter Stammdaten → Eigentümer: Eigentümer mit Anteil am Netto-Logis anlegen und Zimmer zuordnen. „Abrechnung (PDF)“ nutzt den unter Berichte eingestellten Zeitraum."),
    ("Handy-Ansicht", "Unter Stammdaten → Handy-Ansicht einschalten. Housekeeping öffnet die angezeigte Adresse im Handy-Browser (gleiches WLAN), meldet sich mit der PIN an und setzt Zimmer auf sauber, schmutzig, kontrolliert oder gesperrt. Anreisen und Abreisen des Tages sind markiert."),
    ("Tastatur", "F1 Hilfe, F2 Zimmerplan, F3 Gäste, F4 Verfügbarkeit, F6 Reservierungen, Strg+N neue Reservierung."),
];

impl App {
    pub fn express_window(&mut self, ctx: &egui::Context) {
        if !self.x.express_open {
            return;
        }
        let mut open = true;
        let mut go = false;
        egui::Window::new("Expressbuchung").open(&mut open).collapsible(false).show(ctx, |ui| {
            ui.label("Nachname des Gastes");
            let r = ui.text_edit_singleline(&mut self.x.express_name);
            go = ui.button("Freies Zimmer buchen und einchecken").clicked() || (r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
        });
        if go {
            let today = self.today;
            let name = self.x.express_name.trim().to_string();
            let room = self
                .rooms
                .iter()
                .filter(|r| r.hk == Housekeeping::Clean || r.hk == Housekeeping::Inspected)
                .find(|r| self.db.room_free(r.id, today, today + Duration::days(1), None).unwrap_or(false))
                .cloned();
            match room {
                None => self.err("Kein freies, sauberes Zimmer für heute"),
                Some(room) => {
                    let price = self.cats.iter().find(|c| c.id == room.category_id).map(|c| c.price_cents).unwrap_or(0);
                    let res = self.db.save_guest(&Guest { last_name: name, country: "DE".into(), nationality: "DE".into(), ..Default::default() }).and_then(|g| {
                        self.db.create_reservation(&NewReservation {
                            guest_id: g,
                            room_id: Some(room.id),
                            category_id: room.category_id,
                            arrival: today,
                            departure: today + Duration::days(1),
                            adults: 1,
                            rate_cents: price,
                            ..Default::default()
                        })
                    });
                    if let Some(id) = self.report(res) {
                        let ci = self.db.check_in(id, today);
                        if self.report(ci).is_some() {
                            self.ok(&format!("Zimmer {} gebucht und eingecheckt", room.number));
                            self.selected = Some(id);
                            self.x.express_open = false;
                            self.x.express_name.clear();
                        }
                    }
                }
            }
        }
        if !open {
            self.x.express_open = false;
        }
    }

    pub fn help_window(&mut self, ctx: &egui::Context) {
        if !self.x.help_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Hilfe").open(&mut open).default_width(560.0).show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label("Suche:");
                ui.text_edit_singleline(&mut self.x.help_q);
            });
            let q = self.x.help_q.to_lowercase();
            egui::ScrollArea::vertical().max_height(420.0).show(ui, |ui| {
                for (t, body) in HELP {
                    if q.is_empty() || t.to_lowercase().contains(&q) || body.to_lowercase().contains(&q) {
                        ui.strong(*t);
                        ui.label(*body);
                        ui.add_space(6.0);
                    }
                }
            });
        });
        if !open {
            self.x.help_open = false;
        }
    }
}

impl App {
    /// Unterschriftenfeld für den digitalen Meldeschein.
    pub fn sign_window(&mut self, ctx: &egui::Context) {
        let Some((rid, mut strokes)) = self.x.sign.take() else { return };
        let mut open = true;
        let mut save = false;
        let mut clear = false;
        egui::Window::new("Meldeschein – Unterschrift").open(&mut open).collapsible(false).show(ctx, |ui| {
            if let Some(r) = self.db.reservation(rid).ok().flatten() {
                let g = self.db.guest(r.guest_id).ok().flatten().unwrap_or_default();
                ui.label(format!("{} · {} – {}", g.display(), date_de(r.arrival), date_de(r.departure)));
                ui.label(format!("Geburtsdatum: {} · Staatsangehörigkeit: {} · Ausweis: {}", g.birthdate, g.nationality, g.id_number));
            }
            ui.label("Bitte hier unterschreiben:");
            let (resp, p) = ui.allocate_painter(egui::vec2(460.0, 150.0), egui::Sense::drag());
            let rect = resp.rect;
            p.rect_filled(rect, 4.0, egui::Color32::WHITE);
            if resp.drag_started() {
                strokes.push(vec![]);
            }
            if let (true, Some(pos)) = (resp.dragged(), resp.interact_pointer_pos()) {
                if let Some(s) = strokes.last_mut() {
                    s.push(((pos.x - rect.left()) / rect.width(), (pos.y - rect.top()) / rect.height()));
                }
            }
            for s in &strokes {
                let pts: Vec<egui::Pos2> = s.iter().map(|(x, y)| egui::pos2(rect.left() + x * rect.width(), rect.top() + y * rect.height())).collect();
                p.add(egui::Shape::line(pts, egui::Stroke::new(2.0, egui::Color32::BLACK)));
            }
            ui.horizontal(|ui| {
                clear = ui.button("Löschen").clicked();
                save = ui.add_enabled(!strokes.is_empty(), egui::Button::new("Speichern (PDF)")).clicked();
            });
        });
        if clear {
            strokes.clear();
        }
        if save {
            if let Some(r) = self.db.reservation(rid).ok().flatten() {
                let g = self.db.guest(r.guest_id).ok().flatten().unwrap_or_default();
                let pd = format!("{}, {}", self.hotel.city, date_de(self.today));
                let bytes = pdf::registration_pdf_signed(&self.hotel, &g, &r, &strokes, &pd);
                let name = format!("Meldeschein-{}-signiert.pdf", r.id);
                self.save_and_open(&name, bytes);
                let path = crate::paths::docs_dir().join(&name);
                let _ = self.db.add_correspondence(Some(g.id), Some(r.id), "Meldeschein", "digital unterschrieben", "", &path.to_string_lossy());
            }
            return;
        }
        if open {
            self.x.sign = Some((rid, strokes));
        }
    }
}
