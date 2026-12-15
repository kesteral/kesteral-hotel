#!/usr/bin/env python3
"""Rechnet aus tools/parity.txt den Fortschritt aus und schreibt PARITAET.md."""
import sys, pathlib, collections
here = pathlib.Path(__file__).parent
rows = [l.rstrip("\n").split("|") for l in (here / "parity.txt").read_text().splitlines() if l and not l.startswith("#")]
label = {"OK": "umgesetzt", "TEIL": "teilweise", "TODO": "offen (machbar)", "EXT": "braucht Dritte", "NA": "-"}
w = {"OK": 1.0, "TEIL": 0.5, "TODO": 0.0, "EXT": 0.0}
items = [r for r in rows if r[3] != "NA"]
total = len(items); score = sum(w[r[3]] for r in items)
own = [r for r in items if r[3] != "EXT"]
own_score = sum(w[r[3]] for r in own)
cnt = collections.Counter(r[3] for r in items)
pct_all = 100 * score / total
pct_own = 100 * own_score / len(own)
out = ["# Funktionsparität HoKesteral zu HoRes (semper)\n",
       "Quellen: semper-edv.de (Leistungsumfang, Screenshots, Interfaces, Automatisierungen, Preise, News), Infomappe (IM), Schnell-Einführung (SE), Was ist neu 2024 (WN), Preislisten. Eigene Zählung, ein Punkt = eine Funktion.\n",
       f"**Fortschritt gesamt: {pct_all:.0f} %** ({score:g} von {total} Funktionen; teilweise zählt halb)  ",
       f"**Fortschritt ohne Funktionen, die Dritte brauchen: {pct_own:.0f} %** ({own_score:g} von {len(own)})\n",
       f"Umgesetzt {cnt['OK']} · teilweise {cnt['TEIL']} · offen (machbar) {cnt['TODO']} · braucht Dritte {cnt['EXT']}\n",
       "„Braucht Dritte“ = Herstellerzugang (API/Zertifikate), Hardware oder behördliche Zertifizierung. Solche Funktionen lassen sich ohne diese Dritten weder verlässlich bauen noch prüfen.\n"]
mod = collections.OrderedDict()
for r in rows: mod.setdefault(r[1], []).append(r)
for m, rs in mod.items():
    out.append(f"\n## {m}\n\n| ID | Funktion | Status | Beleg |\n|---|---|---|---|")
    for r in rs: out.append(f"| {r[0]} | {r[2]} | {label[r[3]]} | {r[4]} |")
(here.parent / "PARITAET.md").write_text("\n".join(out) + "\n")
print(f"gesamt {pct_all:.0f}% ({score:g}/{total}) | ohne Dritte {pct_own:.0f}% ({own_score:g}/{len(own)}) | {dict(cnt)}")
