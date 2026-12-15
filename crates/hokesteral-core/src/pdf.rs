//! Minimaler PDF-Schreiber (A4, Helvetica, WinAnsi) ohne externe Abhängigkeiten,
//! plus die Dokumentvorlagen Rechnung, Bestätigung und Meldeschein.

use crate::model::*;

const W: f32 = 595.28;
const H: f32 = 841.89;
const LEFT: f32 = 56.0;
const RIGHT: f32 = W - 50.0;

/// Helvetica-Zeichenbreiten (1/1000 em) für ASCII 32..=126.
const HELV: [u16; 95] = [
    278, 278, 355, 556, 556, 889, 667, 191, 333, 333, 389, 584, 278, 333, 278, 278, // ' ' .. '/'
    556, 556, 556, 556, 556, 556, 556, 556, 556, 556, 278, 278, 584, 584, 584, 556, // '0' .. '?'
    1015, 667, 667, 722, 722, 667, 611, 778, 722, 278, 500, 667, 556, 833, 722, 778, // '@' .. 'O'
    667, 778, 722, 667, 611, 722, 667, 944, 667, 667, 611, 278, 278, 278, 469, 556, // 'P' .. '_'
    333, 556, 556, 500, 556, 556, 278, 556, 556, 222, 222, 500, 222, 833, 556, 556, // '`' .. 'o'
    556, 556, 333, 500, 278, 556, 500, 722, 500, 500, 500, 334, 260, 334, 584, // 'p' .. '~'
];

pub fn text_width(s: &str, size: f32, bold: bool) -> f32 {
    let mut w = 0.0;
    for c in s.chars() {
        let u = if (' '..='~').contains(&c) { HELV[(c as u8 - 32) as usize] as f32 } else { 556.0 };
        w += if bold && !c.is_ascii_digit() { u * 1.06 } else { u };
    }
    w * size / 1000.0
}

fn winansi(s: &str) -> Vec<u8> {
    let mut out = vec![];
    for c in s.chars() {
        let b = match c {
            '€' => 0x80,
            '–' => 0x96,
            '—' => 0x97,
            '„' => 0x84,
            '“' => 0x93,
            '”' => 0x94,
            '•' => 0x95,
            '…' => 0x85,
            c if (c as u32) >= 0x20 && (c as u32) < 0x7f => c as u8,
            c if (0xA0..0x100).contains(&(c as u32)) => c as u32 as u8,
            _ => b'?',
        };
        if matches!(b, b'(' | b')' | b'\\') {
            out.push(b'\\');
        }
        out.push(b);
    }
    out
}

#[derive(Default)]
pub struct Page {
    ops: Vec<u8>,
}
impl Page {
    pub fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, s: &str) {
        self.ops.extend(format!("BT /F{} {size} Tf {x:.2} {y:.2} Td (", if bold { 2 } else { 1 }).bytes());
        self.ops.extend(winansi(s));
        self.ops.extend(b") Tj ET\n");
    }
    pub fn text_right(&mut self, x_right: f32, y: f32, size: f32, bold: bool, s: &str) {
        let w = text_width(s, size, bold);
        self.text(x_right - w, y, size, bold, s);
    }
    pub fn line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, width: f32) {
        self.ops.extend(format!("{width} w {x1:.2} {y1:.2} m {x2:.2} {y2:.2} l S\n").bytes());
    }
    pub fn fill_gray(&mut self, x: f32, y: f32, w: f32, h: f32, gray: f32) {
        self.ops.extend(format!("{gray} g {x:.2} {y:.2} {w:.2} {h:.2} re f 0 g\n").bytes());
    }
}

#[derive(Default)]
pub struct Doc {
    pages: Vec<Page>,
    title: String,
}
impl Doc {
    pub fn new(title: &str) -> Doc {
        Doc { pages: vec![Page::default()], title: title.to_string() }
    }
    pub fn page(&mut self) -> &mut Page {
        self.pages.last_mut().unwrap()
    }
    pub fn new_page(&mut self) {
        self.pages.push(Page::default());
    }
    pub fn finish(self) -> Vec<u8> {
        let mut out: Vec<u8> = b"%PDF-1.4\n%\xE2\xE3\xCF\xD3\n".to_vec();
        let mut offsets: Vec<usize> = vec![];
        let n = self.pages.len();
        // Objekte: 1 Katalog, 2 Seitenbaum, 3/4 Schriften, 5 Info, dann je Seite (Inhalt, Seite)
        let obj = |out: &mut Vec<u8>, offsets: &mut Vec<usize>, body: Vec<u8>| {
            offsets.push(out.len());
            out.extend(format!("{} 0 obj\n", offsets.len()).bytes());
            out.extend(body);
            out.extend(b"\nendobj\n");
        };
        obj(&mut out, &mut offsets, b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
        let kids: Vec<String> = (0..n).map(|i| format!("{} 0 R", 7 + i * 2)).collect();
        obj(&mut out, &mut offsets, format!("<< /Type /Pages /Kids [{}] /Count {n} >>", kids.join(" ")).into_bytes());
        obj(&mut out, &mut offsets, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec());
        obj(&mut out, &mut offsets, b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold /Encoding /WinAnsiEncoding >>".to_vec());
        let mut info = b"<< /Producer (HoKesteral) /Title (".to_vec();
        info.extend(winansi(&self.title));
        info.extend(b") >>");
        obj(&mut out, &mut offsets, info);
        for (i, p) in self.pages.iter().enumerate() {
            let mut body = format!("<< /Length {} >>\nstream\n", p.ops.len()).into_bytes();
            body.extend(&p.ops);
            body.extend(b"endstream");
            obj(&mut out, &mut offsets, body);
            obj(
                &mut out,
                &mut offsets,
                format!(
                    "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {W} {H}] /Contents {} 0 R /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> >>",
                    6 + i * 2
                )
                .into_bytes(),
            );
        }
        let xref = out.len();
        out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len() + 1).bytes());
        for o in &offsets {
            out.extend(format!("{o:010} 00000 n \n").bytes());
        }
        out.extend(format!("trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n", offsets.len() + 1).bytes());
        out
    }
}

fn hotel_header(p: &mut Page, h: &Hotel) {
    let mut y = H - 56.0;
    p.text_right(RIGHT, y, 15.0, true, &h.name);
    for l in [
        h.street.clone(),
        format!("{} {}", h.zip, h.city).trim().to_string(),
        if h.phone.is_empty() { String::new() } else { format!("Tel. {}", h.phone) },
        h.email.clone(),
        if h.vat_id.is_empty() { String::new() } else { format!("USt-IdNr. {}", h.vat_id) },
    ] {
        if !l.is_empty() {
            y -= 12.0;
            p.text_right(RIGHT, y, 9.0, false, &l);
        }
    }
}

fn footer(p: &mut Page, h: &Hotel, page: usize, pages: usize) {
    p.line(LEFT, 52.0, RIGHT, 52.0, 0.5);
    let mut parts = vec![h.name.clone()];
    if !h.iban.is_empty() {
        parts.push(format!("IBAN {}", h.iban));
    }
    if !h.vat_id.is_empty() {
        parts.push(format!("USt-IdNr. {}", h.vat_id));
    }
    p.text(LEFT, 40.0, 8.0, false, &parts.join("  ·  "));
    p.text_right(RIGHT, 40.0, 8.0, false, &format!("Seite {page} von {pages}"));
}

fn address_block(p: &mut Page, h: &Hotel, g: &Guest) {
    let sender = format!("{} · {} · {} {}", h.name, h.street, h.zip, h.city);
    p.text(LEFT, H - 150.0, 7.0, false, &sender);
    p.line(LEFT, H - 153.0, LEFT + text_width(&sender, 7.0, false), H - 153.0, 0.3);
    let mut y = H - 170.0;
    let mut lines = vec![];
    if !g.company.is_empty() {
        lines.push(g.company.clone());
    }
    let name = if g.first_name.is_empty() { g.last_name.clone() } else { format!("{} {}", g.first_name, g.last_name) };
    lines.push(name);
    lines.push(g.street.clone());
    lines.push(format!("{} {}", g.zip, g.city).trim().to_string());
    if !g.country.is_empty() && g.country.to_uppercase() != "DE" {
        lines.push(g.country.clone());
    }
    for l in lines.iter().filter(|l| !l.is_empty()) {
        p.text(LEFT, y, 10.5, false, l);
        y -= 13.5;
    }
}

/// Freitext-Anschrift (Rechnungsempfänger eines Rechnungsfensters).
fn recipient_block(p: &mut Page, h: &Hotel, text: &str) {
    let sender = format!("{} · {} · {} {}", h.name, h.street, h.zip, h.city);
    p.text(LEFT, H - 150.0, 7.0, false, &sender);
    p.line(LEFT, H - 153.0, LEFT + text_width(&sender, 7.0, false), H - 153.0, 0.3);
    let mut y = H - 170.0;
    for l in text.lines().filter(|l| !l.trim().is_empty()).take(7) {
        p.text(LEFT, y, 10.5, false, l.trim());
        y -= 13.5;
    }
}

/// Kürzt Text auf eine Breite (mit „…“).
fn fit(s: &str, size: f32, w: f32) -> String {
    if text_width(s, size, false) <= w {
        return s.to_string();
    }
    let mut out = String::new();
    for c in s.chars() {
        if text_width(&format!("{out}{c}..."), size, false) > w {
            break;
        }
        out.push(c);
    }
    format!("{out}...")
}

/// Liste/Statistik als PDF (A4 hoch, automatische Spaltenbreiten, mehrseitig).
pub fn table_pdf(h: &Hotel, t: &crate::reportlib::Table) -> Vec<u8> {
    let size = 8.0;
    let avail = RIGHT - LEFT;
    let n = t.columns.len().max(1);
    let mut widths: Vec<f32> = (0..n)
        .map(|i| {
            let mut w = text_width(&t.columns[i], size, true);
            for r in t.rows.iter().chain(std::iter::once(&t.sums)) {
                if let Some(c) = r.get(i) {
                    w = w.max(text_width(c, size, false));
                }
            }
            w.min(220.0) + 8.0
        })
        .collect();
    let total: f32 = widths.iter().sum();
    if total > avail {
        for w in &mut widths {
            *w *= avail / total;
        }
    }
    let rows_per_page = 62usize;
    let mut all: Vec<(&Vec<String>, bool)> = t.rows.iter().map(|r| (r, false)).collect();
    if !t.sums.is_empty() {
        all.push((&t.sums, true));
    }
    let chunks: Vec<&[(&Vec<String>, bool)]> = if all.is_empty() { vec![&all[..]] } else { all.chunks(rows_per_page).collect() };
    let pages = chunks.len();
    let mut doc = Doc::new(&t.title);
    for (pi, chunk) in chunks.iter().enumerate() {
        if pi > 0 {
            doc.new_page();
        }
        let p = doc.page();
        p.text(LEFT, H - 50.0, 9.0, false, &h.name);
        p.text(LEFT, H - 68.0, 13.0, true, &t.title);
        let mut y = H - 92.0;
        let mut x = LEFT;
        for (i, c) in t.columns.iter().enumerate() {
            p.text(x, y, size, true, &fit(c, size, widths[i] - 4.0));
            x += widths[i];
        }
        p.line(LEFT, y - 3.0, RIGHT, y - 3.0, 0.5);
        y -= 13.0;
        for (row, bold) in chunk.iter() {
            let mut x = LEFT;
            if *bold {
                p.line(LEFT, y + 9.0, RIGHT, y + 9.0, 0.3);
            }
            for (i, c) in row.iter().enumerate().take(n) {
                p.text(x, y, size, *bold, &fit(c, size, widths[i] - 4.0));
                x += widths[i];
            }
            y -= 11.0;
        }
        p.line(LEFT, 52.0, RIGHT, 52.0, 0.5);
        p.text_right(RIGHT, 40.0, 8.0, false, &format!("Seite {} von {pages}", pi + 1));
    }
    doc.finish()
}

/// Rechnung oder Gutschrift als PDF.
pub fn invoice_pdf(
    h: &Hotel,
    g: &Guest,
    r: &Reservation,
    room: &str,
    inv: &Invoice,
    orig_number: Option<&str>,
    lines: &[Posting],
) -> Vec<u8> {
    invoice_pdf_copies(h, g, r, room, inv, orig_number, lines, 0)
}

/// Rechnung mit Layout und Sprache aus den Einstellungen; `copies` zusätzliche Exemplare mit Vermerk „Kopie“.
#[allow(clippy::too_many_arguments)]
pub fn invoice_pdf_copies(
    h: &Hotel,
    g: &Guest,
    r: &Reservation,
    room: &str,
    inv: &Invoice,
    orig_number: Option<&str>,
    lines: &[Posting],
    copies: usize,
) -> Vec<u8> {
    let lb = crate::texts::labels(&h.doc_lang);
    let en = h.doc_lang == "en";
    let netto = h.invoice_layout == "netto";
    let compact = h.invoice_layout == "kompakt";
    let (fs, rh) = if compact { (8.5, 12.0) } else { (9.5, 15.0) };
    let credit = inv.kind == InvoiceKind::Credit;
    let title = if credit { lb.credit } else { lb.invoice };
    let t = totals(lines);

    // Seitenaufteilung: erste Seite hat weniger Platz (Kopf), Folgeseiten mehr.
    let first_rows = if compact { 21usize } else { 17 };
    let next_rows = if compact { 48usize } else { 38 };
    let tail_rows = 8 + t.vat_lines.len();
    let mut chunks: Vec<&[Posting]> = vec![];
    let mut rest = lines;
    let mut cap = first_rows;
    while rest.len() > cap {
        let (a, b) = rest.split_at(cap);
        chunks.push(a);
        rest = b;
        cap = next_rows;
    }
    let last_fits = rest.len() + tail_rows <= cap;
    chunks.push(rest);
    let pages = chunks.len() + if last_fits { 0 } else { 1 };

    let mut doc = Doc::new(&format!("{title} {}", inv.number));
    for copy in 0..=copies {
    for (i, chunk) in chunks.iter().enumerate() {
        if i > 0 || copy > 0 {
            doc.new_page();
        }
        let p = doc.page();
        if copy > 0 {
            p.text(RIGHT - 60.0, H - 30.0, 14.0, true, if en { "COPY" } else { "KOPIE" });
        }
        let mut y;
        if i == 0 {
            hotel_header(p, h);
            if inv.recipient.trim().is_empty() {
                address_block(p, h, g);
            } else {
                recipient_block(p, h, &inv.recipient);
            }
            let mut iy = H - 160.0;
            for (k, v) in [
                (if en { "Invoice no.:" } else { "Rechnungs-Nr.:" }, inv.number.clone()),
                (if en { "Date:" } else { "Datum:" }, date_de(inv.created)),
                (if en { "Booking:" } else { "Reservierung:" }, r.id.to_string()),
                (if en { "Room:" } else { "Zimmer:" }, room.to_string()),
                (if en { "Stay:" } else { "Aufenthalt:" }, format!("{} – {}", date_de(r.arrival), date_de(r.departure))),
            ] {
                p.text(330.0, iy, 9.0, false, k);
                p.text(400.0, iy, 9.0, true, &v);
                iy -= 12.5;
            }
            let heading = match orig_number {
                Some(o) if credit => format!("{title} {} {} {o}", inv.number, if en { "for invoice" } else { "zu Rechnung" }),
                _ => format!("{title} {}", inv.number),
            };
            p.text(LEFT, H - 285.0, 15.0, true, &heading);
            y = H - 315.0;
        } else {
            p.text(LEFT, H - 60.0, 10.0, true, &format!("{title} {} (Fortsetzung)", inv.number));
            y = H - 90.0;
        }
        // Tabellenkopf
        p.fill_gray(LEFT - 4.0, y - 4.0, RIGHT - LEFT + 8.0, 16.0, 0.9);
        p.text(LEFT, y, 9.0, true, lb.date);
        p.text(112.0, y, 9.0, true, lb.description);
        p.text_right(340.0, y, 9.0, true, lb.qty);
        p.text_right(420.0, y, 9.0, true, &if netto { format!("{} ({})", lb.unit, lb.net) } else { lb.unit.to_string() });
        p.text_right(495.0, y, 9.0, true, &if netto { format!("{} ({})", lb.total, lb.net) } else { lb.total.to_string() });
        p.text_right(RIGHT, y, 9.0, true, lb.vat);
        y -= 18.0;
        for l in chunk.iter() {
            let mut txt = l.text.clone();
            if !l.extra_text.is_empty() {
                txt += &format!(" – {}", l.extra_text);
            }
            while text_width(&txt, fs, false) > 220.0 && txt.chars().count() > 4 {
                txt.pop();
            }
            let (unit, tot) = if netto { (crate::billing::net_of(l.unit_cents, l.vat), crate::billing::net_of(l.total_cents(), l.vat)) } else { (l.unit_cents, l.total_cents()) };
            p.text(LEFT, y, fs, false, &date_de(l.date)[..6]);
            p.text(112.0, y, fs, false, &txt);
            p.text_right(340.0, y, fs, false, &l.qty.to_string());
            p.text_right(420.0, y, fs, false, &euro(unit));
            p.text_right(495.0, y, fs, false, &euro(tot));
            p.text_right(RIGHT, y, fs, false, &if l.vat == 0 { "–".to_string() } else { format!("{} %", l.vat) });
            y -= rh;
        }
        let is_last_chunk = i == chunks.len() - 1;
        if is_last_chunk && last_fits {
            summary(p, &t, h, y);
        }
        footer(p, h, i + 1, pages);
    }
    if !last_fits {
        doc.new_page();
        let p = doc.page();
        p.text(LEFT, H - 60.0, 10.0, true, &format!("{title} {} (Fortsetzung)", inv.number));
        summary(p, &t, h, H - 100.0);
        footer(p, h, pages, pages);
    }
    }
    doc.finish()
}

fn summary(p: &mut Page, t: &Totals, h: &Hotel, mut y: f32) {
    let lb = crate::texts::labels(&h.doc_lang);
    p.line(LEFT, y + 6.0, RIGHT, y + 6.0, 0.5);
    y -= 10.0;
    for l in &t.vat_lines {
        if l.rate == 0 {
            p.text(300.0, y, 9.0, false, lb.not_taxable);
            p.text_right(RIGHT, y, 9.0, false, &euro(l.gross));
        } else {
            p.text(300.0, y, 9.0, false, &format!("{} {} %", lb.net, l.rate));
            p.text_right(430.0, y, 9.0, false, &euro(l.net));
            p.text(440.0, y, 9.0, false, lb.vat);
            p.text_right(RIGHT, y, 9.0, false, &euro(l.vat));
        }
        y -= 13.0;
    }
    y -= 4.0;
    p.fill_gray(296.0, y - 5.0, RIGHT - 296.0 + 4.0, 18.0, 0.9);
    p.text(300.0, y, 11.0, true, lb.gross_total);
    p.text_right(RIGHT, y, 11.0, true, &euro(t.charges));
    y -= 34.0;
    for l in h.invoice_footer.lines() {
        p.text(LEFT, y, 9.0, false, l);
        y -= 12.0;
    }
}

/// Reservierungsbestätigung.
pub fn confirmation_pdf(h: &Hotel, g: &Guest, r: &Reservation, category: &str, room: Option<&str>, today: chrono::NaiveDate) -> Vec<u8> {
    let mut doc = Doc::new("Reservierungsbestätigung");
    let p = doc.page();
    hotel_header(p, h);
    address_block(p, h, g);
    p.text(330.0, H - 160.0, 9.0, false, "Datum:");
    p.text(400.0, H - 160.0, 9.0, true, &date_de(today));
    p.text(330.0, H - 172.5, 9.0, false, "Reservierung:");
    p.text(400.0, H - 172.5, 9.0, true, &r.id.to_string());
    p.text(LEFT, H - 285.0, 15.0, true, "Reservierungsbestätigung");
    let salutation = if g.first_name.is_empty() { format!("Sehr geehrte Damen und Herren, {}", g.last_name) } else { format!("Sehr geehrte(r) {} {},", g.first_name, g.last_name) };
    let mut y = H - 315.0;
    p.text(LEFT, y, 10.5, false, &salutation);
    y -= 20.0;
    p.text(LEFT, y, 10.5, false, "vielen Dank für Ihre Reservierung. Wir bestätigen Ihnen gern:");
    y -= 26.0;
    let mut rows = vec![
        ("Anreise", date_de(r.arrival)),
        ("Abreise", date_de(r.departure)),
        ("Nächte", r.nights().to_string()),
        ("Personen", r.adults.to_string()),
        ("Zimmerkategorie", category.to_string()),
    ];
    if let Some(no) = room {
        rows.push(("Zimmer", no.to_string()));
    }
    rows.push(("Preis je Nacht", format!("{} (inkl. MwSt)", euro(r.rate_cents))));
    rows.push(("Frühstück", if r.breakfast { format!("ja, {} je Person und Nacht", euro(h.breakfast_cents)) } else { "nein".into() }));
    if h.city_tax_cents > 0 && !r.tax_exempt {
        rows.push(("Kurtaxe", format!("{} je Person und Nacht", euro(h.city_tax_cents))));
    }
    for (k, v) in rows {
        p.text(LEFT, y, 10.5, false, k);
        p.text(190.0, y, 10.5, true, &v);
        y -= 16.0;
    }
    y -= 14.0;
    p.text(LEFT, y, 10.5, false, "Wir freuen uns auf Ihren Besuch.");
    y -= 16.0;
    p.text(LEFT, y, 10.5, false, "Mit freundlichen Grüßen");
    p.text(LEFT, y - 14.0, 10.5, true, &h.name);
    footer(doc.page(), h, 1, 1);
    doc.finish()
}

/// Meldeschein nach § 30 BMG (für ausländische Gäste).
/// Einfacher Brief (Mahnung, Korrespondenz): Text mit Zeilenumbruch.
pub fn letter_pdf(h: &Hotel, title: &str, body: &str) -> Vec<u8> {
    let mut doc = Doc::new(title);
    let p = doc.page();
    hotel_header(p, h);
    p.text(LEFT, H - 200.0, 15.0, true, title);
    let mut y = H - 230.0;
    for para in body.lines() {
        let mut line = String::new();
        for w in para.split_whitespace() {
            if line.chars().count() + w.chars().count() > 90 {
                p.text(LEFT, y, 10.5, false, &line);
                y -= 14.0;
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(w);
        }
        p.text(LEFT, y, 10.5, false, &line);
        y -= 14.0;
        if y < 90.0 {
            break;
        }
    }
    footer(doc.page(), h, 1, 1);
    doc.finish()
}

pub fn registration_pdf(h: &Hotel, g: &Guest, r: &Reservation) -> Vec<u8> {
    registration_pdf_signed(h, g, r, &[], "")
}

/// Meldeschein mit digitaler Unterschrift: Striche in Einheitskoordinaten (0..1, y nach unten) und Ort/Datum.
pub fn registration_pdf_signed(h: &Hotel, g: &Guest, r: &Reservation, strokes: &[Vec<(f32, f32)>], place_date: &str) -> Vec<u8> {
    let mut doc = Doc::new("Meldeschein");
    let p = doc.page();
    hotel_header(p, h);
    p.text(LEFT, H - 120.0, 16.0, true, "Meldeschein");
    p.text(LEFT, H - 136.0, 9.0, false, "für Beherbergungsstätten nach §§ 29, 30 Bundesmeldegesetz");
    let mut y = H - 175.0;
    let name = if g.first_name.is_empty() { g.last_name.clone() } else { format!("{} {}", g.first_name, g.last_name) };
    let addr = format!("{}, {} {}, {}", g.street, g.zip, g.city, g.country).replace(", ,", ",");
    let rows = [
        ("Ankunftstag", date_de(r.arrival)),
        ("Voraussichtl. Abreise", date_de(r.departure)),
        ("Familienname, Vorname", name),
        ("Geburtsdatum", g.birthdate.clone()),
        ("Staatsangehörigkeit", g.nationality.clone()),
        ("Anschrift", addr),
        ("Ausweis / Pass-Nr.", g.id_number.clone()),
        ("Zahl der Mitreisenden", (r.adults - 1).max(0).to_string()),
    ];
    for (k, v) in rows {
        p.text(LEFT, y, 9.5, false, k);
        p.text(210.0, y, 11.0, true, &v);
        p.line(205.0, y - 3.0, RIGHT, y - 3.0, 0.3);
        y -= 26.0;
    }
    p.text(LEFT, y, 9.5, false, "Mitreisende (Name, Staatsangehörigkeit)");
    y -= 4.0;
    let comp: Vec<&str> = r.companions.lines().collect();
    for i in 0..4 {
        y -= 20.0;
        if let Some(c) = comp.get(i) {
            p.text(210.0, y + 3.0, 10.5, false, c);
        }
        p.line(LEFT, y, RIGHT, y, 0.3);
    }
    y -= 60.0;
    if !place_date.is_empty() {
        p.text(LEFT, y + 4.0, 10.0, false, place_date);
    }
    let (sx, sy, sw, shh) = (310.0, y + 2.0, RIGHT - 310.0, 50.0);
    for s in strokes {
        for w in s.windows(2) {
            p.line(sx + w[0].0 * sw, sy + (1.0 - w[0].1) * shh, sx + w[1].0 * sw, sy + (1.0 - w[1].1) * shh, 1.0);
        }
    }
    if !strokes.is_empty() {
        p.text(310.0, y - 22.0, 7.0, false, "Digital unterschrieben am Bildschirm");
    }
    p.line(LEFT, y, 260.0, y, 0.5);
    p.text(LEFT, y - 11.0, 8.5, false, "Ort, Datum");
    p.line(310.0, y, RIGHT, y, 0.5);
    p.text(310.0, y - 11.0, 8.5, false, "Unterschrift des Gastes");
    p.text(LEFT, y - 50.0, 8.0, false, "Aufbewahrung: ein Jahr ab Abreise, Vernichtung innerhalb von drei Monaten danach (§ 30 Abs. 4 BMG).");
    footer(doc.page(), h, 1, 1);
    doc.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn sample() -> (Hotel, Guest, Reservation) {
        let h = Hotel { name: "Hotel (Test) \\ Süd".into(), street: "Weg 1".into(), zip: "12345".into(), city: "Ort".into(), iban: "DE00".into(), ..Default::default() };
        let g = Guest { last_name: "Müller".into(), first_name: "Zoë".into(), street: "Str. 2".into(), zip: "1".into(), city: "X".into(), country: "FR".into(), nationality: "FR".into(), ..Default::default() };
        let d = NaiveDate::from_ymd_opt(2026, 7, 1).unwrap();
        let r = Reservation { id: 1, guest_id: 1, room_id: None, category_id: 1, arrival: d, departure: d + chrono::Duration::days(2), adults: 2, status: Status::CheckedIn, rate_cents: 10700, breakfast: true, note: String::new(), companions: "Max M., FR".into(), tax_exempt: false, ..Default::default() };
        (h, g, r)
    }

    fn lines(n: usize) -> Vec<Posting> {
        (0..n)
            .map(|i| Posting {
                id: i as i64,
                reservation_id: 1,
                date: NaiveDate::from_ymd_opt(2026, 7, 1).unwrap(),
                kind: "lodging".into(),
                text: format!("Logis € {i}"),
                qty: 1,
                unit_cents: 10700,
                vat: 7,
                invoice_id: Some(1),
                ..Default::default()
            })
            .collect()
    }

    fn check(bytes: &[u8], pages: usize) {
        assert!(bytes.starts_with(b"%PDF-1.4"));
        assert!(bytes.ends_with(b"%%EOF\n"));
        let s = String::from_utf8_lossy(bytes);
        assert!(s.contains(&format!("/Count {pages}")), "Seitenzahl {pages}");
        // startxref zeigt auf "xref"
        let pos: usize = s.rsplit("startxref\n").next().unwrap().lines().next().unwrap().parse().unwrap();
        assert_eq!(&bytes[pos..pos + 4], b"xref");
        // jeder xref-Offset zeigt auf "N 0 obj"
        let xs = String::from_utf8_lossy(&bytes[pos..]).to_string();
        let mut n = 1;
        for line in xs.lines().skip(3) {
            if !line.ends_with(" n ") {
                break;
            }
            let off: usize = line[..10].parse().unwrap();
            assert!(bytes[off..].starts_with(format!("{n} 0 obj").as_bytes()), "obj {n}");
            n += 1;
        }
        assert!(n > 5);
    }

    #[test]
    fn invoice_single_and_multi_page_are_well_formed() {
        let (h, g, r) = sample();
        for (rows, pages) in [(3usize, 1usize), (60, 3), (17, 2)] {
            let ls = lines(rows);
            let inv = Invoice { id: 1, number: "R-2026-000001".into(), reservation_id: Some(1), created: r.arrival, total_cents: 0, kind: InvoiceKind::Invoice, credit_for: None, ..Default::default() };
            let pdf = invoice_pdf(&h, &g, &r, "101", &inv, None, &ls);
            check(&pdf, pages);
        }
    }

    #[test]
    fn other_documents_are_well_formed() {
        let (h, g, r) = sample();
        check(&confirmation_pdf(&h, &g, &r, "DZ", Some("101"), r.arrival), 1);
        check(&registration_pdf(&h, &g, &r), 1);
        assert!(g.needs_registration_form());
    }

    #[test]
    fn table_pdf_is_well_formed() {
        let (h, _, _) = sample();
        let t = crate::reportlib::Table {
            title: "Liste".into(),
            columns: vec!["A".into(), "B".into()],
            rows: (0..100).map(|i| vec![format!("Zeile {i} mit sehr langem Text, der gekürzt werden muss, damit er passt"), "€ 1".into()]).collect(),
            sums: vec!["Summe".into(), "x".into()],
        };
        check(&table_pdf(&h, &t), 2);
    }

    #[test]
    fn umlauts_and_euro_are_encoded_as_winansi() {
        assert_eq!(winansi("ü€"), vec![0xFC, 0x80]);
        assert_eq!(winansi("(a)"), b"\\(a\\)".to_vec());
        assert!(text_width("100,00 €", 10.0, false) > 0.0);
    }
}
