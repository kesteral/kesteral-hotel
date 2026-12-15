//! Domänenmodell. Geldbeträge sind ganze Cent (i64), Preise sind Brutto.

use chrono::NaiveDate;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Status {
    Option,
    Tentative,
    #[default]
    Definite,
    CheckedIn,
    CheckedOut,
    Cancelled,
    NoShow,
}
impl Status {
    pub fn code(self) -> &'static str {
        match self {
            Status::Option => "option",
            Status::Tentative => "tentative",
            Status::NoShow => "no_show",
            Status::Definite => "definite",
            Status::CheckedIn => "checked_in",
            Status::CheckedOut => "checked_out",
            Status::Cancelled => "cancelled",
        }
    }
    pub fn from_code(s: &str) -> Status {
        match s {
            "option" => Status::Option,
            "tentative" => Status::Tentative,
            "no_show" => Status::NoShow,
            "checked_in" => Status::CheckedIn,
            "checked_out" => Status::CheckedOut,
            "cancelled" => Status::Cancelled,
            _ => Status::Definite,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Status::Option => "Option",
            Status::Tentative => "Tentativ",
            Status::NoShow => "Nicht angereist",
            Status::Definite => "Definitiv",
            Status::CheckedIn => "Eingecheckt",
            Status::CheckedOut => "Ausgecheckt",
            Status::Cancelled => "Storniert",
        }
    }
}

impl Status {
    /// Belegt Kapazität (Zimmer/Kategorie).
    pub fn blocks(self) -> bool {
        !matches!(self, Status::Cancelled | Status::NoShow)
    }
    /// Noch nicht eingecheckt und nicht beendet.
    pub fn is_open(self) -> bool {
        matches!(self, Status::Option | Status::Tentative | Status::Definite)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Housekeeping {
    Clean,
    Dirty,
    Inspected,
    OutOfOrder,
}
impl Housekeeping {
    pub fn code(self) -> &'static str {
        match self {
            Housekeeping::Clean => "clean",
            Housekeeping::Dirty => "dirty",
            Housekeeping::Inspected => "inspected",
            Housekeeping::OutOfOrder => "ooo",
        }
    }
    pub fn from_code(s: &str) -> Self {
        match s {
            "dirty" => Housekeeping::Dirty,
            "inspected" => Housekeeping::Inspected,
            "ooo" => Housekeeping::OutOfOrder,
            _ => Housekeeping::Clean,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Housekeeping::Clean => "Sauber",
            Housekeeping::Dirty => "Schmutzig",
            Housekeeping::Inspected => "Kontrolliert",
            Housekeeping::OutOfOrder => "Gesperrt",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Category {
    pub id: i64,
    pub name: String,
    pub price_cents: i64,
    pub capacity: i64,
}

#[derive(Debug, Clone)]
pub struct Room {
    pub id: i64,
    pub number: String,
    pub category_id: i64,
    pub floor: i64,
    pub hk: Housekeeping,
}

#[derive(Debug, Clone, Default)]
pub struct Guest {
    pub id: i64,
    pub last_name: String,
    pub first_name: String,
    pub company: String,
    pub email: String,
    pub phone: String,
    pub street: String,
    pub zip: String,
    pub city: String,
    pub country: String,
    pub notes: String,
    pub birthdate: String,
    pub nationality: String,
    pub id_number: String,
    /// 5 Mailingfelder (Codes) und 5 Individualfelder.
    pub mail: [String; 5],
    pub ind: [String; 5],
    /// Firmen-/Individualpreis je Nacht in Cent (brutto).
    pub special_price_cents: Option<i64>,
    pub color: String,
    pub protected_notes: String,
    pub consent_marketing: bool,
    pub consent_at: String,
    pub anonymized: bool,
}
impl Guest {
    pub fn display(&self) -> String {
        if self.first_name.is_empty() {
            self.last_name.clone()
        } else {
            format!("{}, {}", self.last_name, self.first_name)
        }
    }
    /// Meldeschein-Pflicht gilt seit 1.1.2025 nur noch für ausländische Gäste (§ 29 BMG).
    pub fn needs_registration_form(&self) -> bool {
        let n = self.nationality.trim().to_uppercase();
        !(n.is_empty() || n == "DE" || n == "DEUTSCH" || n == "DEUTSCHLAND" || n == "D")
    }
}

#[derive(Debug, Clone, Default)]
pub struct Reservation {
    pub id: i64,
    pub guest_id: i64,
    pub room_id: Option<i64>,
    pub category_id: i64,
    pub arrival: NaiveDate,
    pub departure: NaiveDate,
    pub adults: i64,
    pub status: Status,
    pub rate_cents: i64,
    pub breakfast: bool,
    pub note: String,
    pub companions: String,
    pub tax_exempt: bool,
    pub booker_id: Option<i64>,
    pub checkin_note: String,
    pub checkout_note: String,
    pub price_code: String,
    pub market_code: String,
    pub origin_code: String,
    pub group_id: Option<i64>,
    pub allotment_id: Option<i64>,
    pub option_until: Option<NaiveDate>,
    pub res_code: String,
    pub invoice_text: String,
}
impl Reservation {
    pub fn nights(&self) -> i64 {
        (self.departure - self.arrival).num_days()
    }
}

#[derive(Debug, Clone, Default)]
pub struct NewReservation {
    pub guest_id: i64,
    pub room_id: Option<i64>,
    pub category_id: i64,
    pub arrival: NaiveDate,
    pub departure: NaiveDate,
    pub adults: i64,
    pub status: Status,
    pub rate_cents: i64,
    pub breakfast: bool,
    pub note: String,
    pub companions: String,
    pub tax_exempt: bool,
    pub booker_id: Option<i64>,
    pub checkin_note: String,
    pub checkout_note: String,
    pub price_code: String,
    pub market_code: String,
    pub origin_code: String,
    pub group_id: Option<i64>,
    pub allotment_id: Option<i64>,
    pub option_until: Option<NaiveDate>,
    pub res_code: String,
    pub invoice_text: String,
}
impl From<&Reservation> for NewReservation {
    fn from(r: &Reservation) -> Self {
        NewReservation {
            guest_id: r.guest_id,
            room_id: r.room_id,
            category_id: r.category_id,
            arrival: r.arrival,
            departure: r.departure,
            adults: r.adults,
            status: r.status,
            rate_cents: r.rate_cents,
            breakfast: r.breakfast,
            note: r.note.clone(),
            companions: r.companions.clone(),
            tax_exempt: r.tax_exempt,
            booker_id: r.booker_id,
            checkin_note: r.checkin_note.clone(),
            checkout_note: r.checkout_note.clone(),
            price_code: r.price_code.clone(),
            market_code: r.market_code.clone(),
            origin_code: r.origin_code.clone(),
            group_id: r.group_id,
            allotment_id: r.allotment_id,
            option_until: r.option_until,
            res_code: r.res_code.clone(),
            invoice_text: r.invoice_text.clone(),
        }
    }
}

/// Steuersätze in Prozent. Speisen seit 1.1.2026 dauerhaft 7 %.
pub const VAT_LODGING: i64 = 7;
pub const VAT_FOOD: i64 = 7;
pub const VAT_STANDARD: i64 = 19;

/// Hotelstammdaten und Voreinstellungen (Tabelle `settings`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hotel {
    pub name: String,
    pub street: String,
    pub zip: String,
    pub city: String,
    pub phone: String,
    pub email: String,
    pub vat_id: String,
    pub iban: String,
    /// Kurtaxe / Beherbergungssteuer je Person und Nacht in Cent (0 = aus).
    pub city_tax_cents: i64,
    /// Frühstückspreis je Person und Nacht in Cent.
    pub breakfast_cents: i64,
    pub invoice_footer: String,
    /// Dokumentsprache für Rechnung/Bestätigung: "de" oder "en".
    pub doc_lang: String,
    /// Rechnungslayout: "standard", "netto" (Nettopreise je Position) oder "kompakt".
    pub invoice_layout: String,
}
impl Hotel {
    pub fn is_configured(&self) -> bool {
        !self.name.trim().is_empty()
    }
}

#[derive(Debug, Clone, Default)]
pub struct Posting {
    pub id: i64,
    pub reservation_id: i64,
    pub date: NaiveDate,
    /// lodging | breakfast | citytax | extra | payment
    pub kind: String,
    pub text: String,
    pub qty: i64,
    pub unit_cents: i64,
    pub vat: i64,
    pub invoice_id: Option<i64>,
    /// Rechnungsfenster 1..=3.
    pub window: i64,
    pub department: String,
    pub article_id: Option<i64>,
    /// Zusatztext, wird auf der Rechnung mitgedruckt (z. B. Stornogrund).
    pub extra_text: String,
    pub currency: String,
    /// Betrag in Fremdwährung (Cent), 0 wenn EUR.
    pub fx_cents: i64,
}
impl Posting {
    pub fn total_cents(&self) -> i64 {
        self.qty * self.unit_cents
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct VatLine {
    pub rate: i64,
    pub gross: i64,
    pub net: i64,
    pub vat: i64,
}
impl VatLine {
    pub fn from_gross(rate: i64, gross: i64) -> VatLine {
        let vat = if rate == 0 { 0 } else { div_round(gross * rate, 100 + rate) };
        VatLine { rate, gross, net: gross - vat, vat }
    }
}

fn div_round(a: i64, b: i64) -> i64 {
    // kaufmännisch runden, auch bei negativen Beträgen
    let half = b / 2;
    if a >= 0 {
        (a + half) / b
    } else {
        -((-a + half) / b)
    }
}

#[derive(Debug, Clone, Default)]
pub struct Totals {
    pub charges: i64,
    pub payments: i64,
    pub open: i64,
    pub vat_lines: Vec<VatLine>,
}

/// Summen und MwSt-Aufteilung aus Brutto-Positionen.
pub fn totals(postings: &[Posting]) -> Totals {
    let mut t = Totals::default();
    let mut grouped: Vec<(i64, i64)> = vec![];
    for p in postings {
        let v = p.total_cents();
        if p.kind == "payment" {
            t.payments += -v;
        } else {
            t.charges += v;
            match grouped.iter_mut().find(|(r, _)| *r == p.vat) {
                Some((_, g)) => *g += v,
                None => grouped.push((p.vat, v)),
            }
        }
    }
    grouped.sort_by_key(|(r, _)| *r);
    t.vat_lines = grouped.into_iter().map(|(r, g)| VatLine::from_gross(r, g)).collect();
    t.open = t.charges - t.payments;
    t
}

pub fn euro(cents: i64) -> String {
    let sign = if cents < 0 { "-" } else { "" };
    let c = cents.abs();
    format!("{sign}{},{:02} €", c / 100, c % 100)
}

pub fn date_de(d: NaiveDate) -> String {
    d.format("%d.%m.%Y").to_string()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum InvoiceKind {
    #[default]
    Invoice,
    Credit,
}

#[derive(Debug, Clone, Default)]
pub struct Invoice {
    pub id: i64,
    pub number: String,
    pub reservation_id: Option<i64>,
    pub created: NaiveDate,
    pub total_cents: i64,
    pub kind: InvoiceKind,
    pub credit_for: Option<i64>,
    pub group_id: Option<i64>,
    pub window: i64,
    /// Rechnungsempfänger als Mehrzeilentext (nachträglich änderbar).
    pub recipient: String,
    pub note: String,
    pub express: bool,
}

#[derive(Debug, Clone)]
pub struct DayStat {
    pub date: NaiveDate,
    pub occupied: i64,
    pub available: i64,
    pub persons: i64,
    pub lodging_net_cents: i64,
}

/// Kennzahlen über einen Zeitraum.
#[derive(Debug, Clone, Default)]
pub struct Kpis {
    pub occupied_nights: i64,
    pub available_nights: i64,
    pub occupancy_pct: f64,
    pub adr_cents: i64,
    pub revpar_cents: i64,
    pub lodging_net_cents: i64,
}
pub fn kpis(days: &[DayStat]) -> Kpis {
    let occ: i64 = days.iter().map(|d| d.occupied).sum();
    let avail: i64 = days.iter().map(|d| d.available).sum();
    let rev: i64 = days.iter().map(|d| d.lodging_net_cents).sum();
    Kpis {
        occupied_nights: occ,
        available_nights: avail,
        occupancy_pct: if avail > 0 { occ as f64 * 100.0 / avail as f64 } else { 0.0 },
        adr_cents: if occ > 0 { rev / occ } else { 0 },
        revpar_cents: if avail > 0 { rev / avail } else { 0 },
        lodging_net_cents: rev,
    }
}

// ------------------------------------------------------------ Stammdaten

#[derive(Debug, Clone, Default)]
pub struct PriceCode {
    pub code: String,
    pub name: String,
    pub price_cents: i64,
    pub breakfast: bool,
    pub category_id: Option<i64>,
}
#[derive(Debug, Clone)]
pub struct PriceStep {
    pub id: i64,
    pub from: NaiveDate,
    pub rate_cents: i64,
}
#[derive(Debug, Clone, Default)]
pub struct Department {
    pub code: String,
    pub name: String,
}
#[derive(Debug, Clone, Default)]
pub struct Article {
    pub id: i64,
    pub number: String,
    pub name: String,
    pub department: String,
    pub price_cents: i64,
    pub vat: i64,
    pub track_stock: bool,
    pub stock: i64,
    pub min_stock: i64,
}
#[derive(Debug, Clone, Default)]
pub struct PayMethod {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub copies: i64,
    /// cash | card | transfer | voucher | debitor
    pub kind: String,
}
#[derive(Debug, Clone, Default)]
pub struct Code {
    pub code: String,
    pub name: String,
}
#[derive(Debug, Clone, Default)]
pub struct OriginCode {
    pub code: String,
    pub name: String,
    pub commission_pct: f64,
}
#[derive(Debug, Clone, Default)]
pub struct Group {
    pub id: i64,
    pub name: String,
    pub status: String,
    pub remark: String,
    pub invoice_text: String,
    pub res_code: String,
    pub contact_guest_id: Option<i64>,
}
#[derive(Debug, Clone)]
pub struct Allotment {
    pub id: i64,
    pub name: String,
    pub category_id: i64,
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub rooms: i64,
    pub release: Option<NaiveDate>,
}
#[derive(Debug, Clone)]
pub struct BillingWindow {
    pub window: i64,
    pub guest_id: Option<i64>,
    pub recipient: String,
    pub note: String,
}
#[derive(Debug, Clone)]
pub struct Message {
    pub id: i64,
    pub reservation_id: Option<i64>,
    pub text: String,
    pub created: String,
    pub done: bool,
}
#[derive(Debug, Clone)]
pub struct Appointment {
    pub id: i64,
    pub due: String,
    pub text: String,
    pub done: bool,
}
#[derive(Debug, Clone)]
pub struct Voucher {
    pub id: i64,
    pub code: String,
    pub value_cents: i64,
    pub balance_cents: i64,
    pub issued: NaiveDate,
    pub expires: Option<NaiveDate>,
    pub status: String,
    pub note: String,
}
#[derive(Debug, Clone)]
pub struct Currency {
    pub code: String,
    pub name: String,
    /// Wert von 1 Einheit Fremdwährung in EUR.
    pub rate: f64,
}
#[derive(Debug, Clone)]
pub struct CashEntry {
    pub id: i64,
    pub date: NaiveDate,
    pub kind: String,
    pub text: String,
    pub cents: i64,
    pub user: String,
}
#[derive(Debug, Clone)]
pub struct Correspondence {
    pub id: i64,
    pub guest_id: Option<i64>,
    pub reservation_id: Option<i64>,
    pub ts: String,
    pub kind: String,
    pub subject: String,
    pub body: String,
    pub path: String,
}
#[derive(Debug, Clone, Default)]
pub struct Template {
    pub id: i64,
    pub name: String,
    pub lang: String,
    pub subject: String,
    pub body: String,
}
#[derive(Debug, Clone)]
pub struct User {
    pub id: i64,
    pub login: String,
    pub name: String,
    pub role: Role,
    pub active: bool,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Supervisor,
    Manager,
    Reception,
    Housekeeping,
}
impl Role {
    pub fn code(self) -> &'static str {
        match self {
            Role::Supervisor => "supervisor",
            Role::Manager => "manager",
            Role::Reception => "reception",
            Role::Housekeeping => "housekeeping",
        }
    }
    pub fn from_code(s: &str) -> Role {
        match s {
            "supervisor" => Role::Supervisor,
            "manager" => Role::Manager,
            "housekeeping" => Role::Housekeeping,
            _ => Role::Reception,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Role::Supervisor => "Supervisor",
            Role::Manager => "Leitung",
            Role::Reception => "Rezeption",
            Role::Housekeeping => "Hausdame/Aushilfe",
        }
    }
    pub fn can(self, p: Perm) -> bool {
        use Perm::*;
        match self {
            Role::Supervisor => true,
            Role::Manager => !matches!(p, ManageUsers),
            Role::Reception => matches!(p, Reservations | Billing | Guests | Housekeeping | CancelReservation | Cash),
            Role::Housekeeping => matches!(p, Housekeeping),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Perm {
    Reservations,
    CancelReservation,
    Billing,
    CancelInvoice,
    Guests,
    DeleteGuests,
    Housekeeping,
    Cash,
    Reports,
    Manager,
    Settings,
    ManageUsers,
}

#[derive(Debug, Clone, Default)]
pub struct ResExtra {
    pub id: i64,
    pub reservation_id: i64,
    pub text: String,
    pub qty: i64,
    pub unit_cents: i64,
    pub vat: i64,
    /// true = täglich, false = einmalig am Anreisetag.
    pub daily: bool,
}
#[derive(Debug, Clone)]
pub struct Debitor {
    pub id: i64,
    pub invoice_id: i64,
    pub guest_id: Option<i64>,
    pub due: NaiveDate,
    pub open_cents: i64,
    pub reminders: i64,
    pub last_reminder: String,
}
#[derive(Debug, Clone, Default)]
pub struct Card {
    pub id: i64,
    pub guest_id: i64,
    pub brand: String,
    pub last4: String,
    pub holder: String,
    pub expiry: String,
}
#[derive(Debug, Clone, Default)]
pub struct MeetingRoom {
    pub id: i64,
    pub name: String,
    pub capacity: i64,
    /// Teilraum von (Raumteilung).
    pub parent_id: Option<i64>,
    pub price_cents: i64,
}
#[derive(Debug, Clone, Default)]
pub struct Event {
    pub id: i64,
    pub guest_id: Option<i64>,
    pub room_id: i64,
    pub date: NaiveDate,
    pub from_time: String,
    pub to_time: String,
    pub title: String,
    pub persons: i64,
    pub status: String,
    pub price_cents: i64,
    pub note: String,
    pub reservation_id: Option<i64>,
}

/// Marketingaktion (Mailing, Newsletter, Anzeige …) mit Erfolgskontrolle.
#[derive(Debug, Clone, Default)]
pub struct Campaign {
    pub id: i64,
    pub name: String,
    pub start: NaiveDate,
    pub end: NaiveDate,
    pub channel: String,
    pub target: String,
    pub notes: String,
    pub status: String,
    pub reached: i64,
    pub bookings: i64,
}

/// Eigentümer (z. B. Ferienwohnung/Apartmenthaus): erhält einen Anteil am Logisumsatz seiner Zimmer.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Owner {
    pub id: i64,
    pub name: String,
    pub address: String,
    pub email: String,
    pub iban: String,
    pub share_pct: f64,
    pub notes: String,
}
