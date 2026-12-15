//! Standardtexte und Dokumentbeschriftungen (Deutsch/Englisch).

use crate::model::Template;

pub fn default_templates() -> Vec<Template> {
    let t = |name: &str, lang: &str, subject: &str, body: &str| Template { id: 0, name: name.into(), lang: lang.into(), subject: subject.into(), body: body.into() };
    vec![
        t(
            "Reservierungsbestätigung",
            "de",
            "Ihre Reservierung Nr. {nummer} im {hotel}",
            "Guten Tag {name},\n\nvielen Dank für Ihre Reservierung. Wir bestätigen Ihnen gerne:\n\nAnreise: {anreise}\nAbreise: {abreise} ({naechte} Nächte)\nKategorie: {kategorie}\nPersonen: {personen}\nPreis pro Nacht: {preis}\n\nWir freuen uns auf Ihren Besuch.\n\nMit freundlichen Grüßen\n{hotel}\n{hotel_adresse}\nTel. {hotel_telefon}",
        ),
        t(
            "Reservierungsbestätigung",
            "en",
            "Your reservation no. {nummer} at {hotel}",
            "Dear {name},\n\nthank you for your reservation. We are pleased to confirm:\n\nArrival: {anreise}\nDeparture: {abreise} ({naechte} nights)\nRoom type: {kategorie}\nGuests: {personen}\nRate per night: {preis}\n\nWe look forward to welcoming you.\n\nKind regards\n{hotel}\n{hotel_adresse}\nPhone {hotel_telefon}",
        ),
        t(
            "Angebot / Option",
            "de",
            "Ihr Angebot vom {hotel}",
            "Guten Tag {name},\n\ngerne halten wir für Sie bis zum {option_bis} folgendes Zimmer frei:\n\n{anreise} – {abreise}, {kategorie}, {personen} Person(en), {preis} pro Nacht.\n\nBitte bestätigen Sie uns die Buchung bis zu diesem Datum.\n\nMit freundlichen Grüßen\n{hotel}",
        ),
        t(
            "Angebot / Option",
            "en",
            "Your offer from {hotel}",
            "Dear {name},\n\nwe are holding the following room for you until {option_bis}:\n\n{anreise} – {abreise}, {kategorie}, {personen} guest(s), {preis} per night.\n\nPlease confirm your booking by this date.\n\nKind regards\n{hotel}",
        ),
        t(
            "Stornobestätigung",
            "de",
            "Stornierung Ihrer Reservierung Nr. {nummer}",
            "Guten Tag {name},\n\nhiermit bestätigen wir die Stornierung Ihrer Reservierung vom {anreise} bis {abreise}.\n\nMit freundlichen Grüßen\n{hotel}",
        ),
        t(
            "Stornobestätigung",
            "en",
            "Cancellation of your reservation no. {nummer}",
            "Dear {name},\n\nwe hereby confirm the cancellation of your reservation from {anreise} to {abreise}.\n\nKind regards\n{hotel}",
        ),
    ]
}

/// Beschriftungen für Dokumente.
pub struct Labels {
    pub invoice: &'static str,
    pub credit: &'static str,
    pub date: &'static str,
    pub stay: &'static str,
    pub qty: &'static str,
    pub description: &'static str,
    pub unit: &'static str,
    pub total: &'static str,
    pub vat: &'static str,
    pub net: &'static str,
    pub gross_total: &'static str,
    pub paid: &'static str,
    pub open: &'static str,
    pub not_taxable: &'static str,
    pub confirmation: &'static str,
    pub arrival: &'static str,
    pub departure: &'static str,
    pub room_type: &'static str,
    pub guests: &'static str,
    pub rate: &'static str,
}

pub fn labels(lang: &str) -> Labels {
    if lang == "en" {
        Labels {
            invoice: "Invoice",
            credit: "Credit note",
            date: "Date",
            stay: "Stay",
            qty: "Qty",
            description: "Description",
            unit: "Unit price",
            total: "Amount",
            vat: "VAT",
            net: "net",
            gross_total: "Total (incl. VAT)",
            paid: "Paid",
            open: "Balance due",
            not_taxable: "Not taxable (local tax)",
            confirmation: "Reservation confirmation",
            arrival: "Arrival",
            departure: "Departure",
            room_type: "Room type",
            guests: "Guests",
            rate: "Rate per night",
        }
    } else {
        Labels {
            invoice: "Rechnung",
            credit: "Gutschrift / Storno",
            date: "Datum",
            stay: "Aufenthalt",
            qty: "Menge",
            description: "Bezeichnung",
            unit: "Einzelpreis",
            total: "Betrag",
            vat: "MwSt",
            net: "netto",
            gross_total: "Gesamtbetrag brutto",
            paid: "Bezahlt",
            open: "Offener Betrag",
            not_taxable: "Nicht steuerbar (Kurtaxe/Abgaben)",
            confirmation: "Reservierungsbestätigung",
            arrival: "Anreise",
            departure: "Abreise",
            room_type: "Kategorie",
            guests: "Personen",
            rate: "Preis pro Nacht",
        }
    }
}
