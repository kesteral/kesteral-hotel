# Funktionsparität HoKesteral zu HoRes (semper)

Quellen: semper-edv.de (Leistungsumfang, Screenshots, Interfaces, Automatisierungen, Preise, News), Infomappe (IM), Schnell-Einführung (SE), Was ist neu 2024 (WN), Preislisten. Eigene Zählung, ein Punkt = eine Funktion.

**Fortschritt gesamt: 87 %** (125.5 von 145 Funktionen; teilweise zählt halb)  
**Fortschritt ohne Funktionen, die Dritte brauchen: 99 %** (125.5 von 127)

Umgesetzt 125 · teilweise 1 · offen (machbar) 1 · braucht Dritte 18

„Braucht Dritte“ = Herstellerzugang (API/Zertifikate), Hardware oder behördliche Zertifizierung. Solche Funktionen lassen sich ohne diese Dritten weder verlässlich bauen noch prüfen.


## Reservierung

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| R01 | Wochenplan mit Statusfarben, Anlegen/Ändern/Ein-/Auschecken im Plan | umgesetzt | IM6,SC |
| R02 | Monatsplan | umgesetzt | LU |
| R03 | Reservierungsliste (F6) mit Suche | umgesetzt | IM6 |
| R04 | Reservierung zimmergenau und kategoriebezogen, Überbuchungsschutz | umgesetzt | IM2 |
| R05 | Status Option/Definitiv/Storno | umgesetzt | SE76 |
| R06 | Weitere Status Tentativ und No-Show | umgesetzt | SE76,SE89 |
| R07 | Quick-Edit Gastname im Plan | umgesetzt | IM22 |
| R08 | Verschieben im Plan (Drag/Doppelklick) | umgesetzt | SE82 |
| R09 | Historie/Protokoll je Reservierung (wer, wann, was) | umgesetzt | SE82 |
| R10 | Löschen/Stornieren nach Benutzerrecht | umgesetzt | SE82 |
| R11 | Besteller (Firma) plus Gast, 2 Anschriften, Rechnung 2 an Firma | umgesetzt | SE79,NW |
| R12 | Anzeige umschaltbar Firma/Gastname | umgesetzt | SC |
| R13 | Preiscodes (Preis + Arrangement) | umgesetzt | SE73 |
| R14 | Preisplaner (bis 10 Preisänderungen im Aufenthalt) | umgesetzt | IM23 |
| R15 | Zusatzleistungen je Reservierung einmalig/täglich | umgesetzt | IM24 |
| R16 | Marktcode und Herkunftscode (Pflichtfeld konfigurierbar) | umgesetzt | SE73 |
| R17 | Reservierungscodes (z. B. Yield) | umgesetzt | LU |
| R18 | Gruppen: anlegen, Status/Bemerkung/Text/Code für alle oder markierte | umgesetzt | IM42 |
| R19 | Gruppen: Check-in, Storno, automatische Zimmerzuteilung | umgesetzt | IM16 |
| R20 | Kontingente | umgesetzt | LU |
| R21 | Verbindungszimmer und flexible Verknüpfungszimmer | umgesetzt | LU |
| R22 | Check-in-Notiz und Check-out-Notiz (Anzeige bei Checkout/Rechnung) | umgesetzt | IM17 |
| R23 | Reminder: ablaufende Optionen, Reservierungskontrolle | umgesetzt | IM15 |
| R24 | Expressbuchung (Laufkundschaft) | umgesetzt | SE61 |
| R25 | Wochenplansuche und freie Zimmer je Kategorie | umgesetzt | SE81 |
| R26 | Verfügbarkeit mit Optionen/Kontingenten, Ereignis- und Kurzinfo-Spalte | umgesetzt | SC |
| R27 | Prozentwert der online angebotenen Zimmer (0-100 %) | umgesetzt | IM10 |
| R28 | Warnung Enge/Schwache Tage | umgesetzt | NW |
| R29 | Weitere Statusfarben, Farbkombinationen wählbar | umgesetzt | NW |

## Adressen

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| G01 | Gästestamm mit Suche | umgesetzt | IM35 |
| G02 | PLZ/Ort/Bundesland/Vorwahl-Erkennung, lernende Datenbank | umgesetzt | LU,SE84 |
| G03 | 5 Mailingfelder und 5 Individualfelder | umgesetzt | LU |
| G04 | Firmen-/Individualpreis in der Adresskartei | umgesetzt | LU |
| G05 | Gästehistorie: Besuche und Umsatz | umgesetzt | IM35 |
| G06 | Familien-/Begleitpersonen, Partnerkartei | umgesetzt | LU,SC |
| G07 | Geschützter Datenbereich für sensible Daten | umgesetzt | LU |
| G08 | Statusfarben der Adresskarteien | umgesetzt | HR |
| G09 | Adressen zusammenführen | umgesetzt | LU |
| G10 | Selektives Löschen, Adressleichen entfernen | umgesetzt | SE105 |
| G11 | Adressexport nach Excel/Word (CSV) | umgesetzt | LU |
| G12 | Geburtstagsliste (10 Tage) und Geburtstags-Erinnerung | umgesetzt | SC |
| G13 | Terminverwaltung mit minutengenauer Erinnerung | umgesetzt | LU |
| G14 | Notizblock/Übergabebuch mit Archiv | umgesetzt | SC |
| G15 | Nachrichten für Zimmer/Gäste | umgesetzt | SE59 |
| G16 | Anreiselisten nach PLZ | umgesetzt | NW |
| G17 | Felder für Meldegesetz (Geburtsdatum, Staatsangehörigkeit, Ausweis) | umgesetzt | NW |
| G18 | Mailingmodul (20+ Filter, Serienbrief/Liste/Excel/Text) | umgesetzt | IF |
| G19 | Mailing-Einwilligung gespeichert und geprüft | umgesetzt | NW |

## Rechnung

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| B01 | Folio: Buchungen, MwSt-Aufteilung, Storno per Gegenbuchung | umgesetzt | IM37 |
| B02 | Rechnungsfenster (3) mit eigenen Rechnungsadressen | umgesetzt | LU,IM36 |
| B03 | Express-Rechnungen (unbegrenzte Abschlüsse) | umgesetzt | IM36,WN50 |
| B04 | Rechnungsanweisungen (wer zahlt welche Umsätze) | umgesetzt | IM19 |
| B05 | Buchungssplittung und Umbuchen zwischen Fenstern/Zimmern | umgesetzt | LU,SE100 |
| B06 | Abteilungen, Artikel, Finanzwege; Buchen mit Menge/Preis/Text/Zusatztext | umgesetzt | SE96 |
| B07 | Stornobuchung mit Pflicht-Stornogrund | umgesetzt | SE96 |
| B08 | Prozentuale Nachlässe, Skonti, Gutschriften | umgesetzt | IM38 |
| B09 | Rechnung als PDF | umgesetzt | IM39 |
| B10 | Direktversand per E-Mail mit PDF-Anhang | umgesetzt | WN46 |
| B11 | Rechnungsarchiv und Rechnungshistorie | umgesetzt | LU |
| B12 | Vollstorno und Vollstorno mit Neubuchung | umgesetzt | IM41 |
| B13 | Adress-/Textkorrektur nach Abschluss ohne Storno | umgesetzt | WN49 |
| B14 | Netto-Rechnung | umgesetzt | NW |
| B15 | Gruppenrechnung mit Gruppennamen | umgesetzt | LU |
| B16 | Business-Paket (Pauschal in Einzelartikel) | umgesetzt | NW |
| B17 | Mehrere Rechnungslayouts | umgesetzt | NW |
| B18 | Lückenlose Rechnungsnummern | umgesetzt | GoBD |
| B19 | Druckkopien je Finanzweg | umgesetzt | SE98 |
| B20 | Fremdwährungen (bis 90) mit Kurs | umgesetzt | LU |
| B21 | PrePay/PreBill: Vorausrechnung ohne Check-in, Fälligkeit, Erinnerung | umgesetzt | AU |
| B22 | Kurtaxe je Person/Nacht | umgesetzt | DE |
| B23 | Beherbergungs-/Kulturförderabgabe in Prozent vom Logis | umgesetzt | NW |
| B24 | E-/X-Rechnung automatisch beim Abschluss (XRechnung-XML) | umgesetzt | WN47 |

## Kasse

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| K01 | Zahlungsarten, Zahlung buchen | umgesetzt | SE97 |
| K02 | Anzahlung/Deposit | umgesetzt | IM25 |
| K03 | Debitorenverwaltung, Zahlungserinnerung | umgesetzt | LU |
| K04 | Gutscheinverwaltung (Verkauf, Einlösung, Storno) | umgesetzt | LU |
| K05 | Kreditkartenverwaltung (nur maskiert, kein PAN) | umgesetzt | LU |
| K06 | Kassenbuch mit Kassenbericht, Kasse öffnen/schließen | umgesetzt | LU |
| K07 | Passantenverkauf | umgesetzt | SE60 |
| K08 | Warenbestand, Inventurliste, Mindestmenge-Bericht | umgesetzt | LU |
| K09 | TSE-Anbindung (semper Faktura) | braucht Dritte | NW |
| K10 | EC-Zahlterminal (ZVT) | braucht Dritte | WN51 |
| K11 | Hotelomat/Kiosk/Check-in-Terminal | braucht Dritte | WN51 |
| K12 | Gastronomiekassen Vectron/Hypersoft/Casio/Naramis u. a. | braucht Dritte | IF |

## Abschluss

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| T01 | Tagesabschluss mit Prüfung offener Punkte | umgesetzt | SE85 |
| T02 | No-Show-Behandlung beim Abschluss | umgesetzt | SE89 |
| T03 | Vergessener Checkout: um eine Nacht verlängern | umgesetzt | SE90 |
| T04 | Automatikstapel vor/nach dem Abschluss (Listen drucken) | umgesetzt | SE87 |
| T05 | Datenpflege: Prüfen, Indexieren, Optimieren | umgesetzt | SE102 |
| T06 | Geschäftsdatum unabhängig von Uhrzeit | umgesetzt | SE86 |
| T07 | Zimmerpreis wird beim Abschluss aufgebucht | umgesetzt | SE94 |
| T08 | Tägliches Backup | umgesetzt | SE92 |

## Berichte

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| L01 | Anreisen, Abreisen, In-House, Zimmerbelegung | umgesetzt | SC |
| L02 | Kennzahlen Auslastung, ADR, RevPAR | umgesetzt | SC |
| L03 | Forecast Tag/Monat | umgesetzt | LU |
| L04 | Managerbericht Tag/Monat/Jahr | umgesetzt | LU |
| L05 | Jahresvergleich als Balken-/Liniendiagramm | umgesetzt | SE118 |
| L06 | Markt-/Herkunftsstatistik und Provisionsabrechnung | umgesetzt | LU |
| L07 | Umsatzhistorie Firma/Gast/Segment | umgesetzt | LU |
| L08 | Bericht Halb-/Vollpension | umgesetzt | NW |
| L09 | Favoriten und Druckstapel | umgesetzt | SC |
| L10 | Umfangreiche Listenbibliothek (Ziel 40+ Listen; HoRes nennt ca. 200) | umgesetzt | LU |
| L11 | HoRes-Manager: Vergleiche Jahr/Monat/Woche/Tag, Business/Wochenende, nur Supervisor | umgesetzt | IF |
| L12 | Zimmerhistorie | umgesetzt | SE60 |
| L13 | Beherbergungsstatistik-Export | umgesetzt | DE |
| L14 | Umsatz-/Kassenbericht je Zahlungsart | umgesetzt | LU |

## Betrieb

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| H01 | Housekeeping-Status je Zimmer | umgesetzt | SE60 |
| H02 | Hausdamen-Modul: Reinigungslisten, Zuordnung, Bemerkungen | umgesetzt | SE60 |
| U01 | Benutzer, Rollen, Rechte, Anmeldung | umgesetzt | SE107 |
| U02 | Einstellungen je Arbeitsplatz, Favoriten | umgesetzt | IM26 |
| U03 | Mehrsprachige Dokumente (Bestätigung, Rechnung) | umgesetzt | SE108 |
| U04 | Änderungsprotokoll (Audit) | umgesetzt | GoBD |
| U05 | Hilfe/Handbuch mit Suche im Programm | umgesetzt | SE60 |
| U06 | Einrichtungsassistent | umgesetzt | - |

## Datenschutz

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| D01 | Einwilligungsprotokoll (Datum, Zeit, Mitarbeiter, Nachweis) | umgesetzt | NW |
| D02 | Automatische Löschung von Adressen nach Frist | umgesetzt | NW |
| D03 | Auskunftsexport eines Gastes | umgesetzt | DSGVO |

## Meldeschein

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| M01 | Meldeschein-PDF für ausländische Gäste | umgesetzt | BMG |
| M02 | Digitaler Meldeschein mit Unterschrift im Haus | umgesetzt | AU |
| M03 | Online-Meldeschein/Online-Check-in über Anbieter (HelloGuest, Alturos) | braucht Dritte | WN51 |

## Korrespondenz

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| C01 | Vorlagen, Bestätigung/Angebot (F7), Historie aller Briefe/Mails | umgesetzt | IM21,IM34 |
| C02 | Reservierungsbestätigung als PDF | umgesetzt | IM34 |
| C03 | Dokumentspeicherung (PDFs im Datenordner) | umgesetzt | NW |
| C04 | Marketingaktionen planen und verwalten | umgesetzt | NW |

## Schnittstellen

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| S01 | FIAS/IFC8-Basis (Telefon, Pay-TV, Kassen, Schlüssel) über TCP | braucht Dritte | IF |
| S02 | Telefon-Gebührenübernahme herstellerspezifisch | braucht Dritte | IF |
| S03 | Pay-TV herstellerspezifisch | braucht Dritte | IF |
| S04 | Kartenschließsysteme Häfele/Vingcard/EVVA/Messerschmidt | braucht Dritte | IF |
| S05 | Internet MSI/Cisco | braucht Dritte | IF |
| S06 | DATEV-Buchungsstapel (Export) | umgesetzt | IF |
| S07 | FiBu Addison/UNIX | braucht Dritte | IF |
| S08 | Wellness/SPA-Manager | braucht Dritte | IF |
| S09 | Channelmanager DIRS21/Hotel NetSolutions/Spider/SiteMinder | braucht Dritte | IF |
| S10 | Gästebewertung Customer Alliance | braucht Dritte | NW |
| S11 | Buchungsengine caesar | braucht Dritte | IF |

## Plattform

| ID | Funktion | Status | Beleg |
|---|---|---|---|
| P01 | Windows 10/11 und Linux, eine native EXE | umgesetzt | HR |
| P02 | Mehrplatzbetrieb im Netzwerk | offen (machbar) | LU |
| P03 | Cloud/Terminalserver-Betrieb | braucht Dritte | CL |
| P04 | Mobile App (Android/iOS) | teilweise | NW · Browser-Ansicht für Housekeeping (keine native App) |
| P05 | Automatische Zimmervergabe nach Regeln | umgesetzt | AU |
| P06 | Automatische Zahlungserinnerungen | umgesetzt | AU |
| P07 | Codes/PINs für Türen und Kioske | braucht Dritte | AU |
| P08 | KI-Modul Rate-Shopping | braucht Dritte | AU |
| P09 | Tagungsbereich: Konferenzräume, Raumteilung, Tages-/Wochenplan mit Uhrzeiten | umgesetzt | SE110 |
| P10 | Eigentümerverwaltung | umgesetzt | IF |
