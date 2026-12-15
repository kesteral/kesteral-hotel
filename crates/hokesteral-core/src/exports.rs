//! Exporte: E-Rechnung im Format UN/CEFACT CII (Profil EN 16931 / XRechnung) und DATEV-Buchungsstapel (EXTF).
//! Hinweis: Beide Formate sind nach den öffentlichen Spezifikationen erstellt, aber nicht mit den offiziellen
//! Prüfwerkzeugen (KoSIT-Validator, DATEV) zertifiziert. Bitte vor dem Echtbetrieb mit dem Steuerberater prüfen.

use crate::db::*;
use crate::model::*;
use chrono::NaiveDate;

fn x(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}
fn amt(c: i64) -> String {
    format!("{}{}.{:02}", if c < 0 { "-" } else { "" }, c.abs() / 100, c.abs() % 100)
}

impl Db {
    /// E-Rechnung (CII-XML, EN 16931). Bruttopreise werden in Netto je Steuersatz umgerechnet.
    pub fn xrechnung(&self, inv: &Invoice) -> Result<String> {
        let h = self.hotel()?;
        let lines = self.invoice_lines(inv.id)?;
        let t = totals(&lines);
        let mut rl = inv.recipient.lines().map(str::trim).filter(|l| !l.is_empty());
        let buyer = rl.next().unwrap_or("Gast").to_string();
        let rest: Vec<&str> = rl.collect();
        let (street, city_line) = match rest.len() {
            0 => ("", ""),
            1 => ("", rest[0]),
            n => (rest[n - 2], rest[n - 1]),
        };
        let (bzip, bcity) = city_line.split_once(' ').unwrap_or(("", city_line));
        let type_code = if inv.kind == InvoiceKind::Credit { "381" } else { "380" };
        let date = inv.created.format("%Y%m%d").to_string();
        let mut s = String::from(r#"<?xml version="1.0" encoding="UTF-8"?>
<rsm:CrossIndustryInvoice xmlns:rsm="urn:un:unece:uncefact:data:standard:CrossIndustryInvoice:100" xmlns:ram="urn:un:unece:uncefact:data:standard:ReusableAggregateBusinessInformationEntity:100" xmlns:udt="urn:un:unece:uncefact:data:standard:UnqualifiedDataType:100">
<rsm:ExchangedDocumentContext><ram:GuidelineSpecifiedDocumentContextParameter><ram:ID>urn:cen.eu:en16931:2017</ram:ID></ram:GuidelineSpecifiedDocumentContextParameter></rsm:ExchangedDocumentContext>
"#);
        s += &format!(
            "<rsm:ExchangedDocument><ram:ID>{}</ram:ID><ram:TypeCode>{type_code}</ram:TypeCode><ram:IssueDateTime><udt:DateTimeString format=\"102\">{date}</udt:DateTimeString></ram:IssueDateTime></rsm:ExchangedDocument>\n<rsm:SupplyChainTradeTransaction>\n",
            x(&inv.number)
        );
        let mut net_sum = 0;
        for (i, p) in lines.iter().enumerate() {
            let net = crate::billing::net_of(p.total_cents(), p.vat);
            net_sum += net;
            let unit = crate::billing::net_of(p.unit_cents, p.vat);
            let (cat, rate) = if p.vat == 0 { ("O", 0) } else { ("S", p.vat) };
            s += &format!(
                "<ram:IncludedSupplyChainTradeLineItem><ram:AssociatedDocumentLineDocument><ram:LineID>{}</ram:LineID></ram:AssociatedDocumentLineDocument><ram:SpecifiedTradeProduct><ram:Name>{}</ram:Name></ram:SpecifiedTradeProduct><ram:SpecifiedLineTradeAgreement><ram:NetPriceProductTradePrice><ram:ChargeAmount>{}</ram:ChargeAmount></ram:NetPriceProductTradePrice></ram:SpecifiedLineTradeAgreement><ram:SpecifiedLineTradeDelivery><ram:BilledQuantity unitCode=\"C62\">{}</ram:BilledQuantity></ram:SpecifiedLineTradeDelivery><ram:SpecifiedLineTradeSettlement><ram:ApplicableTradeTax><ram:TypeCode>VAT</ram:TypeCode><ram:CategoryCode>{cat}</ram:CategoryCode>{}</ram:ApplicableTradeTax><ram:SpecifiedTradeSettlementLineMonetarySummation><ram:LineTotalAmount>{}</ram:LineTotalAmount></ram:SpecifiedTradeSettlementLineMonetarySummation></ram:SpecifiedLineTradeSettlement></ram:IncludedSupplyChainTradeLineItem>\n",
                i + 1,
                x(&format!("{} {}", p.date.format("%d.%m."), p.text)),
                amt(unit),
                p.qty,
                if cat == "S" { format!("<ram:RateApplicablePercent>{rate}</ram:RateApplicablePercent>") } else { String::new() },
                amt(net)
            );
        }
        s += &format!(
            "<ram:ApplicableHeaderTradeAgreement><ram:BuyerReference>{}</ram:BuyerReference><ram:SellerTradeParty><ram:Name>{}</ram:Name><ram:PostalTradeAddress><ram:PostcodeCode>{}</ram:PostcodeCode><ram:LineOne>{}</ram:LineOne><ram:CityName>{}</ram:CityName><ram:CountryID>DE</ram:CountryID></ram:PostalTradeAddress>{}{}</ram:SellerTradeParty><ram:BuyerTradeParty><ram:Name>{}</ram:Name><ram:PostalTradeAddress><ram:PostcodeCode>{}</ram:PostcodeCode><ram:LineOne>{}</ram:LineOne><ram:CityName>{}</ram:CityName><ram:CountryID>DE</ram:CountryID></ram:PostalTradeAddress></ram:BuyerTradeParty></ram:ApplicableHeaderTradeAgreement>\n",
            x(&inv.number),
            x(&h.name),
            x(&h.zip),
            x(&h.street),
            x(&h.city),
            if h.email.is_empty() { String::new() } else { format!("<ram:URIUniversalCommunication><ram:URIID schemeID=\"EM\">{}</ram:URIID></ram:URIUniversalCommunication>", x(&h.email)) },
            if h.vat_id.is_empty() { String::new() } else { format!("<ram:SpecifiedTaxRegistration><ram:ID schemeID=\"VA\">{}</ram:ID></ram:SpecifiedTaxRegistration>", x(&h.vat_id)) },
            x(&buyer),
            x(bzip),
            x(street),
            x(bcity)
        );
        let delivery = lines.iter().map(|p| p.date).max().unwrap_or(inv.created).format("%Y%m%d").to_string();
        s += &format!("<ram:ApplicableHeaderTradeDelivery><ram:ActualDeliverySupplyChainEvent><ram:OccurrenceDateTime><udt:DateTimeString format=\"102\">{delivery}</udt:DateTimeString></ram:OccurrenceDateTime></ram:ActualDeliverySupplyChainEvent></ram:ApplicableHeaderTradeDelivery>\n");
        s += "<ram:ApplicableHeaderTradeSettlement><ram:InvoiceCurrencyCode>EUR</ram:InvoiceCurrencyCode>";
        if !h.iban.is_empty() {
            s += &format!("<ram:SpecifiedTradeSettlementPaymentMeans><ram:TypeCode>58</ram:TypeCode><ram:PayeePartyCreditorFinancialAccount><ram:IBANID>{}</ram:IBANID></ram:PayeePartyCreditorFinancialAccount></ram:SpecifiedTradeSettlementPaymentMeans>", x(&h.iban.replace(' ', "")));
        }
        let mut tax_sum = 0;
        let mut basis_sum = 0;
        for l in &t.vat_lines {
            // Steuerbasis = Summe der Positionsnettobeträge dieses Satzes (BR-CO-?: Summe muss zu den Zeilen passen)
            let basis: i64 = lines.iter().filter(|p| p.vat == l.rate).map(|p| crate::billing::net_of(p.total_cents(), p.vat)).sum();
            let tax = l.gross - basis;
            basis_sum += basis;
            tax_sum += tax;
            let (cat, extra) = if l.rate == 0 {
                ("O", "<ram:ExemptionReason>Nicht steuerbar (Kurtaxe/Abgabe)</ram:ExemptionReason>".to_string())
            } else {
                ("S", String::new())
            };
            s += &format!(
                "<ram:ApplicableTradeTax><ram:CalculatedAmount>{}</ram:CalculatedAmount><ram:TypeCode>VAT</ram:TypeCode>{extra}<ram:BasisAmount>{}</ram:BasisAmount><ram:CategoryCode>{cat}</ram:CategoryCode>{}</ram:ApplicableTradeTax>",
                amt(tax),
                amt(basis),
                if cat == "S" { format!("<ram:RateApplicablePercent>{}</ram:RateApplicablePercent>", l.rate) } else { String::new() }
            );
        }
        let gross = basis_sum + tax_sum;
        let paid = if inv.reservation_id.is_some() { 0 } else { self.invoice_direct_payments(inv.id)? };
        s += &format!(
            "<ram:SpecifiedTradePaymentTerms><ram:Description>Zahlbar sofort ohne Abzug</ram:Description></ram:SpecifiedTradePaymentTerms><ram:SpecifiedTradeSettlementHeaderMonetarySummation><ram:LineTotalAmount>{}</ram:LineTotalAmount><ram:TaxBasisTotalAmount>{}</ram:TaxBasisTotalAmount><ram:TaxTotalAmount currencyID=\"EUR\">{}</ram:TaxTotalAmount><ram:GrandTotalAmount>{}</ram:GrandTotalAmount><ram:TotalPrepaidAmount>{}</ram:TotalPrepaidAmount><ram:DuePayableAmount>{}</ram:DuePayableAmount></ram:SpecifiedTradeSettlementHeaderMonetarySummation></ram:ApplicableHeaderTradeSettlement>\n",
            amt(net_sum),
            amt(basis_sum),
            amt(tax_sum),
            amt(gross),
            amt(paid),
            amt(gross - paid)
        );
        s += "</rsm:SupplyChainTradeTransaction>\n</rsm:CrossIndustryInvoice>\n";
        Ok(s)
    }

    /// DATEV-Konten (SKR03-Vorgaben, in den Einstellungen änderbar).
    pub fn datev_accounts(&self) -> Result<[(String, String); 7]> {
        let get = |k: &str, d: &str| -> Result<(String, String)> { Ok((k.to_string(), self.setting(k)?.unwrap_or_else(|| d.to_string()))) };
        Ok([
            get("datev_rev7", "8300")?,
            get("datev_rev19", "8400")?,
            get("datev_rev0", "8200")?,
            get("datev_debitor", "10000")?,
            get("datev_cash", "1000")?,
            get("datev_bank", "1200")?,
            get("datev_advisor", "0")?,
        ])
    }

    /// DATEV-Buchungsstapel (EXTF, Version 700) für Rechnungen und Zahlungen im Zeitraum.
    pub fn datev_export(&self, from: NaiveDate, to: NaiveDate) -> Result<String> {
        let acc = self.datev_accounts()?;
        let a = |k: &str| acc.iter().find(|x| x.0 == k).map(|x| x.1.clone()).unwrap_or_default();
        let now = chrono::Local::now().format("%Y%m%d%H%M%S000").to_string();
        let fy = format!("{}0101", from.format("%Y"));
        let mut s = format!(
            "\"EXTF\";700;21;\"Buchungsstapel\";13;{now};;\"HK\";\"\";\"\";{};0;{fy};4;{};{};\"HoKesteral\";;2;0;0;\"EUR\";;;;;;;\r\n",
            a("datev_advisor"),
            from.format("%Y%m%d"),
            to.format("%Y%m%d")
        );
        s += "Umsatz (ohne Soll/Haben-Kz);Soll/Haben-Kennzeichen;WKZ Umsatz;Kurs;Basis-Umsatz;WKZ Basis-Umsatz;Konto;Gegenkonto (ohne BU-Schlüssel);BU-Schlüssel;Belegdatum;Belegfeld 1;Belegfeld 2;Skonto;Buchungstext\r\n";
        let num = |c: i64| format!("{},{:02}", c.abs() / 100, c.abs() % 100);
        let row = |amount: i64, konto: &str, gegen: &str, d: NaiveDate, beleg: &str, text: &str| {
            format!(
                "{};\"{}\";\"EUR\";;;;{konto};{gegen};;{};\"{}\";;;\"{}\"\r\n",
                num(amount),
                if amount >= 0 { "S" } else { "H" },
                d.format("%d%m"),
                beleg.chars().take(36).collect::<String>(),
                text.replace('"', "").chars().take(60).collect::<String>()
            )
        };
        for inv in self.invoice_archive("", from, to)?.into_iter().rev() {
            let lines = self.invoice_lines(inv.id)?;
            for l in totals(&lines).vat_lines {
                let rev = match l.rate {
                    7 => a("datev_rev7"),
                    19 => a("datev_rev19"),
                    _ => a("datev_rev0"),
                };
                s += &row(l.gross, &a("datev_debitor"), &rev, inv.created, &inv.number, &format!("{} {} %", inv.recipient.lines().next().unwrap_or(""), l.rate));
            }
        }
        let mut st = self.conn.prepare("SELECT date,text,-qty*unit_cents,COALESCE(reservation_id,0) FROM postings WHERE kind='payment' AND date>=? AND date<=? ORDER BY date,id")?;
        let pays: Vec<(String, String, i64, i64)> =
            st.query_map([from.to_string(), to.to_string()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))?.collect::<std::result::Result<_, _>>()?;
        for (dt, text, cents, res) in pays {
            if text.contains("Debitor") || text.contains("Gutschein") {
                continue; // keine Geldbewegung
            }
            let konto = if text.contains("Bar") { a("datev_cash") } else { a("datev_bank") };
            s += &row(cents, &konto, &a("datev_debitor"), d(dt), &format!("Res{res}"), &text);
        }
        Ok(s)
    }
}
