// Übersetzt den Rust-Kern zu WebAssembly und legt ihn für die Oberfläche bereit. Läuft auf Mac, Windows und Linux gleich.
import { execFileSync } from "node:child_process";
import { copyFileSync, mkdirSync } from "node:fs";
import { join, resolve } from "node:path";
import { env } from "node:process";

const root = resolve(import.meta.dirname, "../..");
const target = resolve(root, env.CARGO_TARGET_DIR ?? "target");
const out = join(root, "app/src/requests/generated");

execFileSync("cargo", ["build", "-q", "-p", "logik-wasm", "--target", "wasm32-unknown-unknown", "--release", "--locked"], {
  cwd: root,
  stdio: "inherit",
  env: { ...env, CARGO_TARGET_DIR: target },
});
mkdirSync(out, { recursive: true });
copyFileSync(join(target, "wasm32-unknown-unknown/release/logik_wasm.wasm"), join(out, "logik.wasm"));
