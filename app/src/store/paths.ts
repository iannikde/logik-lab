import type { Files } from "../requests/types";
import { isInside, movePath } from "../requests/storage/files";

/** Reine Regeln für Pfade und Importe. */

export const fileName = (path: string) => path.slice(path.lastIndexOf("/") + 1);
export const folderOf = (path: string) => path.slice(0, Math.max(0, path.lastIndexOf("/")));
export const joinPath = (folder: string, name: string) => (folder ? `${folder}/${name}` : name);
export const endingOf = (path: string) => (fileName(path).includes(".") ? fileName(path).slice(fileName(path).lastIndexOf(".") + 1) : "");
const withoutEnding = (path: string) => path.replace(/\.chip$/, "");

/** Warum ein Name nicht geht, oder `null`. */
export function nameProblem(name: string, taken: Iterable<string>): string | null {
  const clean = name.trim();
  if (!clean) return "Der Name darf nicht leer sein.";
  if (/[\\/:*?"<>|]/.test(clean)) return 'Diese Zeichen gehen in Namen nicht: / \\ : * ? " < > |';
  if (clean.startsWith(".")) return "Der Name darf nicht mit einem Punkt anfangen.";
  const same = clean.toLocaleLowerCase("de");
  for (const other of taken) {
    if (other.toLocaleLowerCase("de") === same) return `„${clean}“ gibt es hier schon.`;
  }
  return null;
}

/** Neue Dateien ohne Endung werden Schaltungen. */
export const withEnding = (name: string) => (/\.[a-z]+$/i.test(name.trim()) ? name.trim() : `${name.trim()}.chip`);

export function freeName(base: string, ending: string, taken: Iterable<string>): string {
  const used = new Set([...taken].map((name) => name.toLocaleLowerCase("de")));
  for (let number = 1; ; number++) {
    const name = `${number === 1 ? base : `${base}-${number}`}${ending}`;
    if (!used.has(name.toLocaleLowerCase("de"))) return name;
  }
}

/** Namen, die direkt in einem Ordner liegen. */
export function namesIn(folder: string, paths: Iterable<string>): string[] {
  const names: string[] = [];
  for (const path of paths) if (folderOf(path) === folder) names.push(fileName(path));
  return names;
}

const IMPORT_LINE = /^([ \t]*import[ \t]+")([^"\n]+)(")/gm;

/** Welche Datei ein Import meint: erst neben der Datei, dann ab dem Projektordner. Wie im Kern. */
export function resolveImport(files: Files, from: string, target: string): string | null {
  const file = target.endsWith(".chip") ? target : `${target}.chip`;
  for (const base of [folderOf(from), ""]) {
    const parts: string[] = [];
    for (const part of joinPath(base, file).split("/")) {
      if (part === "..") parts.pop();
      else if (part !== "." && part !== "") parts.push(part);
    }
    const path = parts.join("/");
    if (path in files) return path;
  }
  return null;
}

/** Kürzester Import: neben der Datei nur der Name, sonst der Weg ab dem Projektordner. */
export function importPath(files: Files, from: string, target: string): string {
  const near = withoutEnding(folderOf(from) && isInside(target, folderOf(from)) ? target.slice(folderOf(from).length + 1) : target);
  return resolveImport(files, from, near) === target ? near : withoutEnding(target);
}

/** Verschiebt Dateien und zieht alle Importe nach, die darauf zeigen. */
export function moveFiles(files: Files, from: string, to: string): Files {
  const moved = Object.fromEntries(Object.entries(files).map(([path, text]) => [movePath(path, from, to), text]));
  const result: Files = {};
  for (const [oldPath, text] of Object.entries(files)) {
    const path = movePath(oldPath, from, to);
    result[path] = !oldPath.endsWith(".chip")
      ? text
      : text.replace(IMPORT_LINE, (line, start: string, target: string, end: string) => {
          const meant = resolveImport(files, oldPath, target);
          if (!meant) return line;
          const now = movePath(meant, from, to);
          return resolveImport(moved, path, target) === now ? line : start + importPath(moved, path, now) + end;
        });
  }
  return result;
}

/** Wo ein neuer Import hinkommt: unter schon vorhandene. `null`, wenn er schon da ist. */
export function importChange(files: Files, path: string, target: string): { at: number; insert: string } | null {
  if (path === target) return null;
  let end = 0;
  for (const found of (files[path] ?? "").matchAll(IMPORT_LINE)) {
    if (resolveImport(files, path, found[2] ?? "") === target) return null;
    end = (found.index ?? 0) + found[0].length;
  }
  const line = `import "${importPath(files, path, target)}"`;
  return end > 0 ? { at: end, insert: `\n${line}` } : { at: 0, insert: `${line}\n\n` };
}

export function addImport(files: Files, path: string, target: string): string | null {
  const change = importChange(files, path, target);
  const text = files[path] ?? "";
  return change && text.slice(0, change.at) + change.insert + text.slice(change.at);
}
