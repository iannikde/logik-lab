import { isTauri } from "@tauri-apps/api/core";

import { browserStorage } from "./browser";
import { diskStorage } from "./disk";
import type { Storage } from "./types";

export type { LoadedProject, ProjectRef, Storage } from "./types";

let current: Storage | null = null;

export function configureStorage(next: Storage) {
  current = next;
}

export function storage(): Storage {
  current ??= isTauri() ? diskStorage : browserStorage;
  return current;
}
