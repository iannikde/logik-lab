import { strFromU8, strToU8, unzipSync, zipSync } from "fflate";

import { isProjectFile, MAX_FILE_SIZE, MAX_FILES } from "./storage/files";
import type { Files, Result } from "./types";

/** Packt ein Projekt in eine Datei, die man verschicken kann. */
export function packProject(name: string, files: Files): Uint8Array {
  return zipSync({ [name]: Object.fromEntries(Object.entries(files).map(([path, text]) => [path, strToU8(text)])) });
}

/** Liest ein geteiltes Projekt. Nur bekannte Textdateien, nie Pfade nach draußen. */
export function unpackProject(fileName: string, data: Uint8Array): Result<{ name: string; files: Files }> {
  let entries: Record<string, Uint8Array>;
  let count = 0;
  try {
    entries = unzipSync(data, {
      filter: (file) => {
        const parts = file.name.split("/");
        const allowed = parts.every((part) => part !== ".." && !part.startsWith(".")) && !file.name.startsWith("/");
        return allowed && isProjectFile(file.name) && file.originalSize <= MAX_FILE_SIZE && ++count <= MAX_FILES;
      },
    });
  } catch {
    return [null, "Diese Datei ist kein lesbares ZIP-Archiv."];
  }
  const paths = Object.keys(entries);
  if (paths.length === 0) return [null, "In diesem Archiv ist kein Logik-Lab-Projekt."];
  const top = paths[0]?.split("/")[0] ?? "";
  const wrapped = paths.every((path) => path.startsWith(`${top}/`));
  const files = Object.fromEntries(
    Object.entries(entries).map(([path, bytes]) => [wrapped ? path.slice(top.length + 1) : path, strFromU8(bytes)]),
  );
  return [{ name: wrapped ? top : fileName.replace(/\.zip$/i, ""), files }, null];
}
