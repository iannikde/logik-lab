#!/bin/sh
# Prüft den Rust-Teil: Format, Hinweise des Übersetzers und alle Tests. Die Testprogramme laufen gleichzeitig.
set -eu
cd "$(dirname "$0")/.."
cargo fmt --check
cargo clippy -q --workspace --all-targets -- -D warnings
out=$(mktemp -d)
trap 'rm -rf "$out"' EXIT
cargo test --workspace --no-run --message-format=json 2>/dev/null |
  sed -n 's/.*"executable":"\([^"]*\)".*"fresh".*/\1/p' | sort -u >"$out/liste"
failed=0
pids=""
while read -r test; do
  "$test" -q >"$out/$(basename "$test").log" 2>&1 &
  pids="$pids $!"
done <"$out/liste"
for pid in $pids; do wait "$pid" || failed=1; done
if [ "$failed" = 1 ]; then grep -hE "panicked|FAILED|error" -A6 "$out"/*.log | head -80; fi
grep -h "test result" "$out"/*.log
exit "$failed"
