# Logik-Lab

Schaltkreise schreiben statt zeichnen, vom ersten Schalter bis zum eigenen Computer. Eine kostenlose Lernumgebung für Digitaltechnik, von der 6. Klasse bis zur Uni.

![Ein Rechner aus NAND-Gattern mit eigenem Betriebssystem](docs/bilder/betriebssystem.webp)

```
chip Halbaddierer {
  in a, b
  out summe, uebertrag

  summe = a ^ b
  uebertrag = a & b
}
```

Aus dem Text entsteht sofort ein Schaltplan, in dem man den Strom fließen sieht. Größere Schaltungen laufen mit vielen Millionen Takten pro Sekunde. Das reicht für eine eigene CPU mit Betriebssystem und eine eigene Grafikkarte.

- **27 Aufgaben mit Prüfung**, von zwei Schaltern bis zu Prozessor und Grafikkarte
- **Fünf Beispiele**, darunter ein 16-Bit-Rechner aus NAND-Gattern und eine Grafikkarte mit acht Kernen
- **Alles sind Textdateien** in normalen Ordnern. Man kann sie umbenennen, teilen und in andere Dateien einbinden
- **Keine Konten, kein Server**, läuft ohne Internet

| Aufgabe lösen | In den Prozessor schauen | Eigene Grafikkarte |
|---|---|---|
| ![Erste Aufgabe mit Schaltplan](docs/bilder/aufgabe.webp) | ![Schaltplan des Prozessors](docs/bilder/prozessor.webp) | ![Grafikkarte zeichnet das Apfelmännchen](docs/bilder/grafikkarte.webp) |

## Installieren

Die neueste Fassung liegt unter [**Releases**](https://github.com/iannikde/logik-lab/releases/latest).

**Windows 10 und 11:** `Logik-Lab_<Version>_x64-setup.exe` laden und starten. Admin-Rechte sind nicht nötig. Für den Computerraum gibt es dieselbe Fassung als `Logik-Lab_<Version>_x64_de-DE.msi`, sie installiert für alle Nutzer und braucht Admin-Rechte. Warnt Windows vor einem unbekannten Herausgeber, auf **Weitere Informationen** und dann auf **Trotzdem ausführen** klicken.

**Mac ab macOS 12, Apple-Chip oder Intel:** `Logik-Lab_<Version>_universal.dmg` laden, öffnen und Logik-Lab in den Ordner „Programme“ ziehen. Beim ersten Start meldet macOS, dass es die App nicht überprüfen kann. Dann **Systemeinstellungen → Datenschutz & Sicherheit** öffnen und weiter unten auf **Dennoch öffnen** klicken.

Beide Warnungen kommen, weil das Projekt kein gekauftes Herausgeber-Zertifikat hat. Gebaut werden die Dateien [öffentlich auf GitHub](.github/workflows/bauen.yml) aus diesem Quelltext.

Projekte liegen danach in `Dokumente/Logik-Lab`. Einen anderen Ort, etwa ein Netzlaufwerk in der Schule, legt die Umgebungsvariable `LOGIKLAB_ORDNER` fest.

## Die Sprache

Zum Nachschlagen: [docs/anleitungen/sprache.md](docs/anleitungen/sprache.md), in der App unter **Hilfe**.

## Selbst bauen

Nötig sind [Rust](https://rustup.rs), Node ab Version 24 und pnpm.

```bash
pnpm --dir app install
```

Im Browser unter <http://localhost:1430>:

```bash
pnpm --dir app dev
```

Als App. Das Ergebnis liegt in `target/release/bundle/`:

```bash
pnpm --dir app tauri build
```

### Kommandozeile

```bash
cargo run --release -p logik-cli -- testen beispiele/mini16-computer
```

| Befehl | Wirkung |
|---|---|
| `pruefen <ordner>` | sucht Fehler |
| `testen <ordner>` | rechnet alle Wahrheitstabellen nach |
| `ausfuehren <ordner>` | startet den Hauptchip, `--takte Zahl`, `--tasten Text` |
| `messen <ordner>` | misst das Tempo mit und ohne Optimierer |
| `bauen <ordner> <datei.wasm>` | schreibt das WebAssembly-Modul |

### Mitarbeiten

Der Aufbau steht in [docs/architektur.md](docs/architektur.md). Vor jedem Commit:

```bash
sh scripts/pruefen.sh
```

```bash
pnpm --dir app check
```

## Lizenz

Wahlweise MIT oder Apache 2.0, siehe [LICENSE](LICENSE). Die Schrift Atkinson Hyperlegible stammt vom Braille Institute und steht unter der SIL Open Font License 1.1.
