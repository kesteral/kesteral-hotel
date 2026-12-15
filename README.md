# HoKesteral – Hotelverwaltung

**Schnelle, lokale Hotelsoftware (PMS) für kleine und mittlere Hotels, Pensionen und Gasthöfe.**
Geschrieben in Rust, läuft auf **Windows 10/11** und Linux, ohne Server, ohne Cloud-Zwang, ohne Abo.

> *English summary: HoKesteral is a fast, offline-first property management system for small hotels, written in Rust (egui + SQLite). The user interface and documents are German; invoices can also be printed in English.*

[![Download](https://img.shields.io/badge/Download-Windows%20Setup-blue)](../../releases/latest)

---

## Installation (Windows)

1. Unter **[Releases](../../releases/latest)** `HoKesteral-Setup-1.1.0.exe` herunterladen und starten.
2. Das Setup installiert ohne Administratorrechte nach `%LOCALAPPDATA%\Programs\HoKesteral`, legt einen
   Startmenü-Eintrag (optional auch einen auf dem Desktop) an und lässt sich über „Apps & Features“ deinstallieren.
3. Ohne Installation geht es auch: `HoKesteral-1.1.0-portable.exe` direkt starten.

- Stille Installation: `HoKesteral-Setup-1.1.0.exe /S`
- Updates: einfach das neue Setup ausführen. Die Daten bleiben erhalten, die Datenbank wird automatisch migriert.
- Es werden keine weiteren Laufzeitbibliotheken benötigt (kein „Visual C++ Redistributable“).

Windows SmartScreen kann beim ersten Start warnen, weil die Datei nicht signiert ist: „Weitere Informationen“ → „Trotzdem ausführen“.

## Funktionen

| Bereich | Umfang |
|---|---|
| **Zimmerplan** | Wochen- und Monatsplan, Statusfarben (einstellbar), Reservierungen per Maus verschieben, Suche, Firmen-/Gastname, Expressbuchung für Laufkundschaft |
| **Reservierung** | Option (mit Ablaufdatum), Tentativ, Definitiv, No-Show, Storno; Besteller/Firma, Preiscodes, Preisplaner, Zusatzleistungen, Markt-/Herkunftscodes, Kontingente, Verbindungszimmer, Check-in-/Check-out-Notizen, Historie |
| **Gruppen** | Gruppenblock, automatische Zimmerzuteilung, Gruppen-Check-in, Gruppenrechnung, Gruppenstorno |
| **Folio & Rechnung** | 3 Rechnungsfenster mit eigenen Empfängern, Rechnungsanweisungen, Express-Rechnungen, Umbuchen/Teilen, Nachlass, Storno mit Pflichtgrund, Gutschriften, Netto-Rechnung, Anschriftkorrektur ohne Storno, Rechnungslayouts, Englisch, Druckkopien je Finanzweg, PDF und Versand per E-Mail |
| **Zahlungen & Kasse** | Finanzwege, Kassenbuch mit Abschluss, Gutscheine, Fremdwährungen, Debitoren mit Mahnwesen, Passantenverkauf, Artikel mit Lager, Business-Pakete |
| **Gäste (CRM)** | Gästekartei mit Historie und Umsatz, PLZ-/Ortserkennung, Mailing- und Individualfelder, Firmenpreis, Familienverknüpfung, Dublettenzusammenführung, maskierte Kreditkarten |
| **Datenschutz (DSGVO)** | Einwilligungsprotokoll, Auskunft, Anonymisierung, Löschfristen |
| **Meldeschein** | PDF oder digital mit Unterschrift am Bildschirm (nur für ausländische Gäste Pflicht) |
| **Tagesabschluss** | Assistent: offene Anreisen, überfällige Abreisen, abgelaufene Optionen, automatische Sicherung, Berichtsstapel, Mahnungen |
| **Berichte** | über 50 Listen und Statistiken, Jahres-/Monatsvergleich, CSV (Excel) und PDF |
| **Büro** | Übergabebuch, Nachrichten, Termine, Geburtstage, Briefvorlagen (DE/EN), Mailing-Selektion, Marketingaktionen, Tagungsräume und Veranstaltungen |
| **Buchhaltung** | DATEV-Buchungsstapel (EXTF), E-Rechnung (CII / EN 16931), GoBD-konforme Nummernkreise |
| **Eigentümer** | Zimmer Eigentümern zuordnen, Abrechnung des Netto-Logis mit Anteil |
| **Handy-Ansicht** | Housekeeping im Handy-Browser über das WLAN (PIN-geschützt, keine App-Installation) |
| **Benutzer** | Rollen (Supervisor, Leitung, Rezeption, Housekeeping) mit Rechten und Anmeldung |
| **Bedienung** | Hell-/Dunkelmodus, Schriftgröße A+/A− (für gute Lesbarkeit), Einstellungen je Arbeitsplatz, Hilfe mit Suche (F1) |

Eine Aufstellung aller Funktionen samt Stand findet sich in [PARITAET.md](PARITAET.md).

## Daten und Sicherung

| | Windows | Linux |
|---|---|---|
| Datenbank | `%APPDATA%\HoKesteral\hokesteral.db` | `~/.local/share/hokesteral/hokesteral.db` |
| Sicherungen (täglich und bei jedem Tagesabschluss) | `%APPDATA%\HoKesteral\Backups` | `~/.local/share/hokesteral/Backups` |
| Rechnungen, E-Rechnungen, Briefe | `%APPDATA%\HoKesteral\Dokumente` | `~/.local/share/hokesteral/Dokumente` |
| Arbeitsplatz-Einstellungen | `%LOCALAPPDATA%\HoKesteral\arbeitsplatz.ini` | `~/.config/HoKesteral/arbeitsplatz.ini` |

Andere Speicherorte lassen sich über die Umgebungsvariablen `HOKESTERAL_HOME` oder `HOKESTERAL_DB` festlegen.
Bei Grafikproblemen unter Windows erzwingt `HOKESTERAL_RENDERER=glow` OpenGL statt DirectX 12.

**Sicherungen bitte zusätzlich extern ablegen** (USB-Stick, NAS, Cloud).

## Wichtige Hinweise für den Echtbetrieb

- **TSE:** Für Barumsätze schreibt § 146a AO eine zertifizierte technische Sicherheitseinrichtung vor. Sie ist **nicht** enthalten und muss extern angebunden werden.
- **DATEV und E-Rechnung** folgen den öffentlichen Formatbeschreibungen, sind aber nicht mit den offiziellen Prüfwerkzeugen zertifiziert. Bitte vor dem Einsatz mit dem Steuerbüro abstimmen.
- **Mehrplatzbetrieb:** Es gibt eine Datenbank je Rechner. Die Datenbank bitte nicht gleichzeitig von mehreren PCs über eine Netzwerkfreigabe öffnen.
- **E-Mail:** Das SMTP-Passwort liegt in der lokalen Datenbank. Am besten ein App-Passwort des Mail-Anbieters verwenden.
- Nicht enthalten sind Schnittstellen, für die Herstellerzugänge oder Zertifizierungen nötig sind (Channelmanager, Kassensysteme, Schließsysteme, Telefonanlagen …).

## Entwicklung

Voraussetzung: [Rust](https://rustup.rs) (stable).

```sh
cargo test --workspace                 # alle Tests
cargo run -p hokesteral -- --demo      # mit Demodaten (eigene demo.db)
cargo run --release -p hokesteral      # echte Datenbank
tools/build-windows.sh                 # Windows-Programm + Installer nach dist/ (unter Linux, mit cargo-xwin)
python3 tools/parity.py                # PARITAET.md aus tools/parity.txt erzeugen
```

Linux braucht für die Oberfläche die üblichen Wayland/X11-Bibliotheken.

### Aufbau

```
crates/
  hokesteral-core/   Geschäftslogik, SQLite-Schema mit Migrationen, PDF, DATEV/E-Rechnung, Tests
  hokesteral-app/    Oberfläche (egui/eframe), Windows: DirectX 12 mit OpenGL als Rückfall
  hokesteral-setup/  Windows-Installer (bettet das Programm ein, keine externen Werkzeuge nötig)
tools/               Build-Skript, Funktionsliste
```

- Beträge werden als ganze Cent in Bruttopreisen gespeichert. Die Mehrwertsteuer beträgt 7 % (Logis und Frühstück) bzw. 19 %.
- Buchungen werden nie gelöscht: Storno erfolgt als Gegenbuchung, Rechnungen werden per Gutschrift storniert.
- Das Datenbankschema ist versioniert (`PRAGMA user_version`). Migrationen laufen beim Start in einer Transaktion.

## Haftungsausschluss

Die Software wird ohne Gewähr bereitgestellt. Steuerliche und rechtliche Anforderungen (GoBD, Kassensicherungsverordnung, Meldegesetz) bitte vor dem Einsatz mit Steuerberatung bzw. zuständiger Stelle klären.
HoRes und semper sind Marken ihrer jeweiligen Inhaber. HoKesteral steht in keiner Verbindung zu ihnen; die Funktionsliste dient nur dem Vergleich.
