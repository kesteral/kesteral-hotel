//! E-Mail-Versand (SMTP mit TLS) für Rechnungen und Briefe mit PDF-Anhang.

use crate::App;
use eframe::egui;
use hokesteral_core::*;
use lettre::message::{header::ContentType, Attachment, Mailbox, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};

pub const KEYS: [(&str, &str); 5] = [("smtp_host", "SMTP-Server"), ("smtp_port", "Port (465 TLS / 587 STARTTLS)"), ("smtp_user", "Benutzer"), ("smtp_pass", "Passwort"), ("smtp_from", "Absender-Adresse")];

pub fn send(db: &Db, to: &str, subject: &str, body: &str, attachment: Option<(&str, Vec<u8>)>) -> std::result::Result<(), String> {
    let get = |k: &str| db.setting(k).ok().flatten().unwrap_or_default();
    let host = get("smtp_host");
    if host.is_empty() {
        return Err("Bitte zuerst den E-Mail-Versand unter Stammdaten einrichten".into());
    }
    let port: u16 = get("smtp_port").parse().unwrap_or(465);
    let from: Mailbox = get("smtp_from").parse().map_err(|e| format!("Absender ungültig: {e}"))?;
    let to: Mailbox = to.parse().map_err(|e| format!("Empfänger ungültig: {e}"))?;
    let text = SinglePart::builder().header(ContentType::TEXT_PLAIN).body(body.to_string());
    let builder = Message::builder().from(from).to(to).subject(subject);
    let msg = match attachment {
        Some((name, bytes)) => builder.multipart(MultiPart::mixed().singlepart(text).singlepart(Attachment::new(name.to_string()).body(bytes, ContentType::parse("application/pdf").unwrap()))),
        None => builder.singlepart(text),
    }
    .map_err(|e| e.to_string())?;
    let relay = if port == 587 { SmtpTransport::starttls_relay(&host) } else { SmtpTransport::relay(&host) }.map_err(|e| e.to_string())?;
    let mailer = relay.port(port).credentials(Credentials::new(get("smtp_user"), get("smtp_pass"))).timeout(Some(std::time::Duration::from_secs(20))).build();
    mailer.send(&msg).map(|_| ()).map_err(|e| format!("Versand fehlgeschlagen: {e}"))
}

impl App {
    pub fn smtp_section(&mut self, ui: &mut egui::Ui) {
        egui::Grid::new("smtp").num_columns(2).show(ui, |ui| {
            for (k, label) in KEYS {
                ui.label(label);
                let mut v = self.db.setting(k).ok().flatten().unwrap_or_default();
                let r = ui.add(egui::TextEdit::singleline(&mut v).password(k == "smtp_pass").desired_width(220.0));
                if r.changed() {
                    let _ = self.db.set_setting(k, v.trim());
                }
                ui.end_row();
            }
        });
        ui.small("Das Passwort wird in der lokalen Datenbank gespeichert. Am besten ein eigenes App-Passwort des Mail-Anbieters verwenden.");
    }

    /// Rechnung als PDF an den Gast senden.
    pub fn mail_invoice(&mut self, inv: &Invoice) {
        let Some(r) = inv.reservation_id.and_then(|id| self.db.reservation(id).ok().flatten()) else { return };
        let g = self.db.guest(r.guest_id).ok().flatten().unwrap_or_default();
        let to = r.booker_id.filter(|_| inv.window == 2).and_then(|b| self.db.guest(b).ok().flatten()).map(|b| b.email).filter(|m| !m.is_empty()).unwrap_or(g.email.clone());
        if to.is_empty() {
            return self.err("Keine E-Mail-Adresse beim Gast hinterlegt");
        }
        let lines = self.db.invoice_lines(inv.id).unwrap_or_default();
        let orig = inv.credit_for.and_then(|id| self.db.invoice(id).ok().flatten()).map(|i| i.number);
        let room = self.room_no(r.room_id);
        let bytes = pdf::invoice_pdf(&self.hotel, &g, &r, &room, inv, orig.as_deref(), &lines);
        let subject = format!("Ihre Rechnung {} – {}", inv.number, self.hotel.name);
        let body = format!("Guten Tag,\n\nanbei erhalten Sie Ihre Rechnung {}.\n\nMit freundlichen Grüßen\n{}", inv.number, self.hotel.name);
        match send(&self.db, &to, &subject, &body, Some((&format!("{}.pdf", inv.number), bytes))) {
            Ok(()) => {
                let _ = self.db.add_correspondence(Some(g.id), Some(r.id), "E-Mail", &subject, &body, &to);
                self.ok(&format!("Rechnung an {to} gesendet"));
            }
            Err(e) => self.err(&e),
        }
    }
}
