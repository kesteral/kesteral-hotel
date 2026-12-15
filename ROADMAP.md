# HoKesteral – Roadmap zur Feature-Parität mit HoRes (semper Hotelsoftware)

Stand: 15.12.2026. Grundlage: Recherche zu HoRes (semper-edv.de, Infomappe 02-2022, News bis HoRes 2027 vom 07.12.2026), zum DACH-PMS-Standard, zum deutschen Recht und zum Rust-Stack.

## Entscheidungen

| Thema | Entscheidung | Grund |
|---|---|---|
| Sprache | Rust | Geschwindigkeit, eine native EXE |
| UI | egui/eframe (reines Rust, OpenGL) | Keine WebView-Abhängigkeit, schneller Start, Belegungsplan direkt gezeichnet, läuft auf Linux, Windows 10 und 11 |
| Datenbank heute | SQLite (eingebettet, WAL) | Einzelplatz auf dem Laptop, null Installation |
| Datenbank später | PostgreSQL über sqlx | Mehrplatzbetrieb, Exclusion-Constraints gegen Doppelbelegung. Vorher muss `Db` hinter ein Trait |
| Geld | ganze Cent (i64), Brutto-Preise | Keine Rundungsfehler, MwSt wird je Satz aus der Summe berechnet |
| Test | Entwicklung und Tests unter CachyOS, Windows per CI und VM | Wine ist für GUI-Abnahme kein Ersatz |

Abweichung von der ursprünglichen Antwort („Tauri + PostgreSQL"): Du wolltest die Software lokal nutzen und hast Geschwindigkeit betont, deshalb egui + SQLite als erster Schritt. Der Kern (`hokesteral-core`) kennt keine UI, ein späterer UI-Wechsel ist möglich.

## Paritätsmatrix HoRes → HoKesteral

Status: ✅ vorhanden (Phase 0) · 🟡 teilweise · ⬜ offen. „Beleg" = auf semper-edv.de belegt, sonst unklar.

| HoRes-Funktion | Beleg | Status | Phase |
|---|---|---|---|
| Zimmerplan (Wochen-/Monatsplan, Farben nach Status) | ja | ✅ Wochenansicht 14/21/31 Tage, Klick zum Anlegen | 0 |
| Reservierung zimmergenau und kategoriebezogen | ja | ✅ inkl. Kapazitätsprüfung | 0 |
| Optionen, Definitiv, Storno | ja | ✅ | 0 |
| Gästestamm, Suche | ja | 🟡 Basisfelder, keine Historie/Mailingfelder | 1 |
| Check-in / Check-out, Notizen | ja | 🟡 ohne Check-in-Notiz und Gästenachrichten | 1 |
| Folio, Buchungen, MwSt-Aufteilung | ja | ✅ 7 % / 19 %, Storno per Gegenbuchung | 0 |
| Rechnung mit lückenloser Nummer | ja | 🟡 nur Klartext, noch kein PDF | 1 |
| Zahlungen, Anzahlung | ja | 🟡 Zahlung buchen, keine Anzahlung/Deposit | 1 |
| Housekeeping-Status | unklar | 🟡 Status je Zimmer, keine Reinigungslisten | 1 |
| Verfügbarkeitsmaske (F4) | ja | 🟡 Zähler in Maske, keine Tabelle | 1 |
| Rechnungsfenster (2–3 + Express), Splitting | ja | ⬜ | 2 |
| Preisplaner (bis 10 Preisänderungen), Preiscodes, Firmenpreise | ja | ⬜ | 2 |
| Zusatzleistungen (einmalig/täglich), Packages | ja | ⬜ | 2 |
| Verbindungs-/Verknüpfungszimmer | ja | ⬜ | 2 |
| Meldeschein digital + Unterschrift, Rückübernahme | ja (HoRes 2027) | ⬜ | 2 |
| Kurtaxe / Beherbergungssteuer | **nicht belegt** | ⬜ konfigurierbar je Gemeinde | 2 |
| Nachtabschluss (Tagesabschluss) | nur Begriff | ⬜ | 2 |
| Gruppen (Reservierung, Zuteilung, Rechnung) | ja | ⬜ | 3 |
| Kontingente, Reservierungscodes | ja | ⬜ | 3 |
| Tagungsräume (Tages-/Wochenplan) | ja | ⬜ | 3 |
| Statistik (200+ Listen, Prognose, Manager) | ja | ⬜ nur Tagesbelegung | 3 |
| Benutzer, Rechte, Audit-Log | ja | ⬜ | 3 |
| Mehrsprachigkeit | ja | ⬜ nur Deutsch | 3 |
| TSE / Kassenbuch / DSFinV-K | ja | ⬜ | 4 |
| E-Rechnung (XRechnung/ZUGFeRD) | ja | ⬜ | 4 |
| DATEV-Export | ja | ⬜ | 4 |
| Kassen-Schnittstellen (Vectron, Hypersoft, …) | ja | ⬜ | 5 |
| Channel Manager (DIRS21, Hotel NetSolutions, Spider) | ja | ⬜ | 5 |
| Telefon, Pay-TV, Schließsysteme (FIAS/IFC8, Vingcard, Häfele, EVVA) | ja | ⬜ | 5 |
| Zahlterminals, Hotelkiosk, PrePay/PreBill | ja | ⬜ | 5 |
| Korrespondenz/Mailing, Geburtstagslisten | ja | ⬜ | 3 |
| Mehrobjekt / Mandanten | **nicht belegt** | ⬜ | 6 |
| Cloud-Betrieb, Mobile-App (Android/iOS) | ja (Ankündigung 11.10.2026) | ⬜ | 6 |
| Geplant bei HoRes 2026: Auto-Zimmerzuteilung, PIN/Codes, KI-Rate-Shopping | ja, „geplant" | ⬜ | 6 |

## Phasen

### Phase 0 – Fundament (erledigt)
Workspace `hokesteral-core` (Domäne, SQLite, Tests) + `hokesteral` (egui). Zimmerplan, Reservierungen, Gäste, Folio, Rechnungsnummer, Housekeeping, Dashboard, Demodaten. 8 Tests grün.

### Phase 1 – Alltagstauglich (Kern von HoRes)
- Gästehistorie, Begleitpersonen, Dubletten zusammenführen
- Reservierung bearbeiten (Daten, Zimmer verschieben per Drag-and-drop im Plan)
- Anzahlungen, Zahlungsarten, Kassenbuch (Tagesbericht)
- Rechnung als PDF (typst), Bestätigung und Anreisebestätigung als PDF, Druck
- Verfügbarkeitsmaske als Tabelle je Kategorie und Tag
- Datenbank-Backup/Restore im Menü, Schema-Migrationen mit Versionsnummer
- Tastaturkürzel analog HoRes (F2 Plan, F4 Verfügbarkeit, F6 Liste)

### Phase 2 – Rechts- und Preislogik
- Raten, Saisons, Preiscodes, Firmenpreise, Packages mit Aufteilung nach Steuersatz (Logis 7 %, Speisen 7 %, Getränke 19 %, Sonstiges 19 %)
- Mehrere Rechnungsfenster und Splitting (Firma/Gast), Rechnungsanweisungen
- Digitaler Meldeschein (§§ 29, 30 BMG: nur ausländische Gäste, Aufbewahrung 1 Jahr, Löschung innerhalb von 3 Monaten danach)
- Kurtaxe / Beherbergungssteuer: Satz, Befreiungen, Bericht je Gemeinde konfigurierbar
- Nachtabschluss mit Prüfliste (offene Anreisen, offene Salden, Statistikmeldung)
- Beherbergungsstatistik-Export (BeherbStatG, Betriebe ab 10 Betten)
- DSGVO: Löschkonzept, Einwilligungsprotokoll, Auskunftsexport

### Phase 3 – Umfang eines Mittelklasse-PMS
- Gruppen, Kontingente, Reservierungscodes, Tagungsräume
- Benutzer, Rollen, Audit-Log, Sperren
- Statistik und Prognose (Auslastung, ADR, RevPAR, Vorjahresvergleich), Export CSV/XLSX
- Korrespondenz-Vorlagen und Mailing, Mehrsprachigkeit
- PostgreSQL-Backend hinter `trait Store`, Mehrplatzbetrieb mit Exclusion-Constraint auf Zimmer × Zeitraum

### Phase 4 – Steuerkonformität
- GoBD: Unveränderbarkeit (Festschreibung, Storno nur per Gegenbuchung ist schon da), Verfahrensdokumentation, Datenzugriff Z1–Z3
- TSE-Anbindung und DSFinV-K-Export, Belegausgabe, Meldung nach § 146a Abs. 4 AO
- E-Rechnung: XRechnung und ZUGFeRD (EN 16931), PDF/A-3, Validierung mit KoSIT/Mustang in der CI
- DATEV-Buchungsstapel (EXTF) mit Erlöskonten je Steuersatz

### Phase 5 – Schnittstellen
- FIAS/IFC8 für Telefon, Pay-TV, Schließsysteme (gemeinsame Basis, dann herstellerspezifisch)
- Kassen: Vectron, Hypersoft, Casio, Naramis u. a. (Zimmerbelastung)
- Channel Manager: DIRS21, Hotel NetSolutions, Spider (OpenTravel-XML)
- Zahlterminals, PrePay/PreBill, Hotelkiosk, Online-Check-in-Anbieter

### Phase 6 – Plattform
- Cloud/Mehrmandant, Mobile-Companion (Housekeeping), Mehrobjekt
- Automatisierungen (Zimmerzuteilung, PINs) und Analyse

## Windows 10 / 11
- Rust-Mindestversion: Windows 10 (Targets `x86_64-pc-windows-msvc`, Tier 1). Windows 10 ist seit 14.10.2025 aus dem Standard-Support, ESU läuft bis längstens Oktober 2028. Die Testmatrix bleibt Win10 22H2 + Win11.
- egui rendert per OpenGL (glow). Auf sehr alten GPUs/VM-Treibern braucht es einen Software-Fallback (Mesa/opengl32sw.dll oder wgpu-Backend). **In Phase 1 prüfen.**
- Release-Build: `cargo xwin build --release --target x86_64-pc-windows-msvc` (setzt Lizenzannahme des Windows SDK voraus) oder CI auf `windows-latest` (`.github/workflows/ci.yml`).
- Test unter CachyOS: Unit-Tests laufen nativ. Für GUI-Abnahme Windows-VM (QEMU/KVM, OVMF, swtpm für Win11).
- Installer: NSIS oder WiX-MSI, Code-Signing mit Zertifikat (Azure Artifact Signing ist für Einzelpersonen außerhalb USA/Kanada eingeschränkt).

## Offene Punkte aus der Recherche (vor Umsetzung klären)
1. **HoRes-Lücken:** Housekeeping, Kurtaxe, Nachtabschluss, Mehrobjekt, Bankett sind öffentlich nicht belegt. Schnell-Einführung und Preisliste 2025 auf semper-edv.de/Downloads lesen. Ein Demo-Termin beim Hersteller liefert die Wahrheit.
2. Frist der Meldung nach BeherbStatG (vermutlich Anfang des Folgemonats) gegen § 2 BeherbStatG prüfen.
3. Frühstücksaufteilung seit 1.1.2026 (Pauschale 85/15 ist nicht als BMF-Regel bestätigt). Steuerberater fragen.
4. BMF-Schreiben zur E-Rechnung (Oktober/Dezember 2026) lesen. Pflicht zur Ausstellung: ab 2027 bei über 800.000 € Vorjahresumsatz, ab 2028 für alle B2B.
5. Ob reine PMS-Folios TSE-pflichtig sind, hängt von der Ausgestaltung ab. Steuerberater fragen. Das Demo rechnet **nicht** steuerlich verbindlich.
6. Österreich und Schweiz sind nicht untersucht (z. B. Registrierkassenpflicht AT).
7. Datenbank-Version von sea-orm und PDF/A-3 in typst sind nicht verifiziert. Nicht benötigt, solange sqlx/rusqlite und ein eigener PDF-Schritt reichen.

## Rechtlicher Hinweis zur Parität
Parität heißt hier: gleicher Funktionsumfang. Oberfläche, Masken, Texte und Code von HoRes werden nicht kopiert. Grundlage sind nur öffentlich beschriebene Funktionen.
