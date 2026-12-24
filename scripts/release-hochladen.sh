#!/usr/bin/env bash
# Legt das Release zum Versions-Tag an oder ergänzt ein vorhandenes um Beschreibung und Dateien. Läuft nur auf GitHub.
# Aufruf: scripts/release-hochladen.sh <windows|mac> <ordner mit den Dateien>
set -euo pipefail
system="$1"
folder="$2"
tag="$GITHUB_REF_NAME"
version="${tag#v}"
notes="$RUNNER_TEMP/notizen.md"

case "$system" in
  windows)
    files=("$folder/Logik-Lab_${version}_x64-setup.exe" "$folder/Logik-Lab_${version}_x64_de-DE.msi")
    bash "$(dirname "$0")/release-notizen.sh" "$version" "$notes"
    ;;
  mac)
    files=("$folder/Logik-Lab_${version}_universal.dmg")
    bash "$(dirname "$0")/release-notizen.sh" "$version" "$notes" mit-mac
    ;;
  *)
    echo "::error::„$system“ ist weder windows noch mac."
    exit 1
    ;;
esac

for file in "${files[@]}"; do
  if ! [[ -s "$file" ]]; then
    echo "::error::Es fehlt $file"
    exit 1
  fi
done

export GH_REPO="$GITHUB_REPOSITORY"
if gh release view "$tag" >/dev/null 2>&1; then
  # Beim zweiten Teil, beim Wiederholen oder wenn jemand das Release schon im Browser angelegt hat.
  gh release upload "$tag" "${files[@]}" --clobber
  gh release edit "$tag" --title "Logik-Lab $version" --notes-file "$notes" --draft=false
else
  options=(--title "Logik-Lab $version" --notes-file "$notes" --verify-tag)
  # Vorabversionen wie 0.2.0-beta.1 ändern den Link auf die neueste Version nicht.
  if [[ "$version" == *-* ]]; then options+=(--prerelease --latest=false); fi
  gh release create "$tag" "${files[@]}" "${options[@]}"
fi
