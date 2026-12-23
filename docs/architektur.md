# Architektur

Der Kern bekommt Texte und liefert Ergebnisse. Er kennt weder Dateien noch Uhr noch Oberfläche. Darum läuft derselbe Kern im Browser, in der Mac- und Windows-App und auf der Kommandozeile.

## Vom Text zur laufenden Schaltung

```
.chip ─ lexer ─ parser ─ project ─ elab ─ connect ─┬─ sim ──────────────── Zeitlupe
                          Importe   Bauteile Netz   │
.isa/.asm ─ asm ─ Speicherinhalt ───────────────────┤
                                                    └─ prove ─ opt ─ wasm ─ Volldampf
                                                       Chips   Um-   Modul
                                                       ersetzen bauen
```

| Schritt (`crates/logik-core/src`) | Aufgabe |
|---|---|
| `lexer`, `parser`, `ast` | Text lesen. Fehler sammeln statt beim ersten aufhören |
| `project` | Alle Dateien, Importe auflösen |
| `elab`, `design` | Größen einsetzen, Wiederholungen ausrollen, Breiten prüfen, Bauteile anlegen |
| `connect`, `netlist` | Leitungen auflösen, Schleifen finden, Reihenfolge festlegen |
| `sim`, `bench` | Zeitlupe Gatter für Gatter, Wahrheitstabellen |
| `prove`, `bdd` | Beweist, dass ein Chip dasselbe tut wie `+`, `&` oder eine Auswahl, und ersetzt ihn dann |
| `opt` | Rechnet Festes aus, legt Gleiches zusammen, macht aus Gattern wieder Busse |
| `wasm`, `compile` | Erzeugt das WebAssembly-Modul und beschreibt dessen Speicher |
| `schematic`, `route` | Ordnet eine Ebene als Schaltplan an |
| `asm`, `image` | Assembler für selbst entworfene Befehlssätze, Speicherinhalte |
| `diag` | Meldungen mit Fundstelle, Hinweis und fertiger Korrektur |

## Zeitlupe und Volldampf

Zwei getrennte Rechenwege mit demselben Ergebnis. Der Wechsel geht in beide Richtungen, weil Register und Speicher in beiden dieselbe Reihenfolge haben. Leitungen dazwischen werden beim Anhalten neu berechnet.

Die Tests bauen Zufallsschaltungen und vergleichen Zeitlupe, unoptimierte und optimierte Fassung Bit für Bit. Mehr Runden: `FUZZ=30 cargo test -p logik-run --test gleichheit`.

## Die App (`app/`)

```
tokens → ui (ohne Zustand) → screens → store (Zustand) → requests → Kern (Worker) oder Dateien
```

- **`requests/core-worker.ts`** hält den Kern als WebAssembly-Modul in einem eigenen Thread. Jeder Auftrag ist JSON, siehe `crates/logik-wasm/src/session.rs`.
- **`requests/run-worker.ts`** führt das erzeugte Modul in einem zweiten Thread aus. So bleibt die Oberfläche bei Volldampf bedienbar.
- **`requests/storage/`** speichert Projekte: im Browser in dessen Speicher oder in einem echten Ordner, in der App immer in echten Ordnern.
- **`store/connect-stores.ts`** verbindet die Stores: Text geändert → prüfen → Chip neu aufbauen.

## Die Desktop-App (`app/src-tauri/`)

Dieselbe Oberfläche in einem Fenster des Systems. In Rust kommt nur dazu, was ein Browser nicht kann: `projects.rs` für Projektordner, `menu.rs` für die Menüleiste auf dem Mac. Die Oberfläche hat keinen allgemeinen Dateizugriff, sondern nur die Befehle in `commands.rs`.

Projekte liegen in `Dokumente/Logik-Lab`. Die Umgebungsvariable `LOGIKLAB_ORDNER` legt einen anderen Ort fest, etwa ein Netzlaufwerk.

## Wo ändert man was

| Vorhaben | Dateien |
|---|---|
| Neuer Operator oder neue Funktion | `lexer`, `parser`, `elab`, dazu `sim`, `wasm` und `opt`, Farben und Vorschläge in `app/src/screens/editor/` |
| Neues Gerät | `design` (Beschreibung), `elab` (Anschluss), `app/src/requests/machine.ts` und `app/src/screens/lab/devices-view.tsx` |
| Neue Aufgabe | Ordner in `lernpfad/` mit `lektion.json`, `aufgabe.md`, `start.chip`, `pruefung.chip`, `loesung.chip` |
| Neues Beispiel | Ordner in `beispiele/` mit `logiklab.json` |
