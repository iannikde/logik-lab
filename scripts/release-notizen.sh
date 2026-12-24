#!/usr/bin/env bash
# Prüft, ob eine Version überall gleich eingetragen ist, und schreibt ihre Release-Notizen aus CHANGELOG.md.
# Aufruf: scripts/release-notizen.sh <version> <zieldatei> [mit-mac]
# Mit „mit-mac“ nennen die Notizen auch die Mac-Datei. Sie kommt erst nach den Windows-Dateien ins Release.
set -euo pipefail
cd "$(dirname "$0")/.."
version="$1"
out="$2"

fail() {
  echo "::error::$1"
  exit 1
}

[[ "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[a-z]+\.[0-9]+)?$ ]] || fail "„$version“ ist keine Version wie 0.2.0 oder 0.2.0-beta.1."

cargo_version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)"
app_version="$(sed -n 's/^  "version": "\(.*\)",/\1/p' app/package.json | head -1)"
[[ "$version" == "$cargo_version" ]] || fail "Der Tag nennt $version, in Cargo.toml steht $cargo_version."
[[ "$version" == "$app_version" ]] || fail "Der Tag nennt $version, in app/package.json steht $app_version."

awk -v v="$version" '
  /^## / { if (found) exit; found = index($0, "## " v " ") == 1 || $0 == "## " v; next }
  found
' CHANGELOG.md >"$out"
grep -q '[^[:space:]]' "$out" || fail "In CHANGELOG.md fehlt der Abschnitt „## $version“."

{
  echo
  echo "### Herunterladen"
  echo
  echo "- **Windows 10 und 11:** \`Logik-Lab_${version}_x64-setup.exe\`, für die meisten die richtige Wahl. Braucht keine Admin-Rechte."
  echo "- **Windows als MSI:** \`Logik-Lab_${version}_x64_de-DE.msi\`, etwa zum Verteilen im Computerraum. Installiert für alle Nutzer und braucht Admin-Rechte."
  if [[ "${3:-}" == mit-mac ]]; then
    echo "- **Mac ab macOS 12:** \`Logik-Lab_${version}_universal.dmg\`, für Apple-Chips und Intel. Öffnen und Logik-Lab in den Ordner „Programme“ ziehen."
  fi
  echo
  echo "Die Dateien haben kein gekauftes Herausgeber-Zertifikat. Beim ersten Start kommt deshalb eine Warnung. So geht es weiter: [Installieren](https://github.com/iannikde/logik-lab#installieren)"
} >>"$out"
