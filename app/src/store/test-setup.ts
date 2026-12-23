/// <reference types="node" />
import { readFileSync } from "node:fs";

import { configureCore } from "../requests/client";
import { CoreModule } from "../requests/core-module";
import { Machine } from "../requests/machine";
import { configureRunner } from "../requests/runner";
import { configureStorage, type LoadedProject, type ProjectRef, type Storage } from "../requests/storage";
import { foldersOf, isInside, movePath } from "../requests/storage/files";
import type { Files } from "../requests/types";

/** Tests benutzen den echten Kern, nur ohne Worker. */
export function useRealCore() {
  const module = new WebAssembly.Module(readFileSync(new URL("../requests/generated/logik.wasm", import.meta.url)));
  const core = new CoreModule(module);
  let queue: Promise<unknown> = Promise.resolve();
  configureCore((request, bytes) => {
    const next = queue.then(() => core.handle(structuredClone(request), bytes));
    queue = next;
    return next;
  });
  configureRunner((listen) => {
    let machine: Machine | null = null;
    let running: ReturnType<typeof setInterval> | undefined;
    return {
      send: async (command) => {
        if (command.type === "start") {
          machine = await Machine.start(command);
          running = setInterval(() => {
            machine?.runBatch(() => performance.now());
            if (machine) listen(machine.frame(0));
          }, 1);
        }
        if (command.type === "inputs") for (const [index, value] of command.values) machine?.setInput(index, value);
        if (command.type === "key") machine?.pressKey(command.code);
        if (command.type === "stop" && machine) {
          clearInterval(running);
          listen(machine.stop(0));
        }
      },
      close: () => clearInterval(running),
    };
  });
}

/** Speicherort im Arbeitsspeicher, der sich wie die echten verhält. */
export function useMemoryStorage(): Map<string, { files: Files; folders: string[] }> {
  const projects = new Map<string, { files: Files; folders: string[] }>();
  const ref = (id: string): ProjectRef => ({ id, name: id, place: "Test", changedAt: 0 });
  const loaded = (id: string): LoadedProject => {
    const found = projects.get(id);
    if (!found) throw new Error(id);
    return { ref: ref(id), files: { ...found.files }, folders: foldersOf(Object.keys(found.files), found.folders) };
  };
  const memory: Storage = {
    kind: "browser",
    canOpenFolder: false,
    list: async () => [[...projects.keys()].map(ref), null],
    create: async (name, files) => {
      projects.set(name, { files: { ...files }, folders: [] });
      return [loaded(name), null];
    },
    load: async ({ id }) => [loaded(id), null],
    openFolder: async () => [null, null],
    writeFile: async ({ id }, path, text) => {
      const project = projects.get(id);
      if (project) project.files[path] = text;
      return [true, null];
    },
    makeFolder: async ({ id }, path) => {
      projects.get(id)?.folders.push(path);
      return [true, null];
    },
    move: async ({ id }, from, to) => {
      const project = projects.get(id);
      if (project) {
        project.files = Object.fromEntries(Object.entries(project.files).map(([path, text]) => [movePath(path, from, to), text]));
        project.folders = project.folders.map((path) => movePath(path, from, to));
      }
      return [true, null];
    },
    remove: async ({ id }, path) => {
      const project = projects.get(id);
      if (project) project.files = Object.fromEntries(Object.entries(project.files).filter(([file]) => !isInside(file, path)));
      return [true, null];
    },
    removeProject: async ({ id }) => {
      projects.delete(id);
      return [true, null];
    },
    saveCopy: async () => [true, null],
  };
  configureStorage(memory);
  return projects;
}

/** Wartet, bis etwas gilt, statt eine feste Zeit zu schlafen. */
export async function until(condition: () => boolean, what: string): Promise<void> {
  const end = Date.now() + 5000;
  while (!condition()) {
    if (Date.now() > end) throw new Error(`Nicht eingetreten: ${what}`);
    await new Promise((resolve) => setTimeout(resolve, 5));
  }
}
