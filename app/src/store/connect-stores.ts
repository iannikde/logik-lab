import type { Files } from "../requests/types";
import { useCheckStore } from "./check-store";
import { useLabStore } from "./lab-store";
import { useProjectStore } from "./project-store";
import { useUiStore } from "./ui-store";

const CHECK_DELAY = 180;

/** Schaltung auf der Startseite: Auch ohne Projekt gibt es sofort etwas zum Anfassen. */
const DEMO: Files = {
  "start.chip": "chip Halbaddierer {\n  in a, b\n  out summe, uebertrag\n  summe = a ^ b\n  uebertrag = a & b\n}\n",
};

const isCircuit = (path: string) => /\.(chip|asm|isa)$/.test(path);

/** Nur Schaltungen und Programme gehen an den Kern, Notizen lösen keine Prüfung aus. */
const circuitFiles = (files: Files): Files => Object.fromEntries(Object.entries(files).filter(([path]) => isCircuit(path)));

const sameFiles = (a: Files, b: Files) => {
  const paths = Object.keys(a);
  return paths.length === Object.keys(b).length && paths.every((path) => a[path] === b[path]);
};

/**
 * Hält die Stores zusammen: Text geändert → prüfen → gezeigten Chip neu aufbauen.
 * Einmal beim Start aufrufen.
 */
export function connectStores(): () => void {
  let checked: Files = {};
  let timer: ReturnType<typeof setTimeout> | undefined;

  /** Zeigt den Chip, der zur geöffneten Datei passt. */
  const follow = async (path: string | null, changed: boolean) => {
    const { chips } = useCheckStore.getState();
    const lab = useLabStore.getState();
    const here = chips.filter((chip) => chip.file === path);
    const shown = chips.find((chip) => chip.file === lab.chip?.file && chip.name === lab.chip.name);
    if (here.length === 0 || (shown && shown.file === path)) {
      if (shown) return changed ? lab.reload() : true;
      if (here.length === 0) {
        const main = chips.find((chip) => chip.main) ?? chips[0];
        if (!main) return lab.close();
        return lab.show(main.file, main.name);
      }
    }
    // Der oberste Chip einer Datei ist meist der, um den es geht.
    const chip = here.find((c) => c.main) ?? here.at(-1);
    if (chip) await lab.show(chip.file, chip.name);
  };

  const stopProject = useProjectStore.subscribe((state, before) => {
    if (state.project?.id !== before.project?.id) {
      useLabStore.getState().close();
      checked = {};
    }
    const files = state.project ? circuitFiles(state.files) : DEMO;
    const maybeNew = state.files !== before.files || state.status !== before.status;
    if (maybeNew && state.status !== "loading" && !sameFiles(files, checked)) {
      const first = Object.keys(checked).length === 0;
      checked = files;
      clearTimeout(timer);
      timer = setTimeout(() => void useCheckStore.getState().check(files), first ? 0 : CHECK_DELAY);
    } else if (state.active !== before.active) {
      void useCheckStore.getState().assemble(state.active);
      void follow(state.active, false);
    }
  });

  const stopCheck = useCheckStore.subscribe((state, before) => {
    if (state.version === before.version) return;
    const { active } = useProjectStore.getState();
    void state.assemble(active);
    void follow(active, true);
  });

  // Hat der Chip Geräte, ist der Bildschirm interessanter als der Plan.
  const stopLab = useLabStore.subscribe((state, before) => {
    const { lab, setLab } = useUiStore.getState();
    if (state.opened === before.opened || !state.opened) return;
    const isNew = state.chip?.name !== before.chip?.name || state.chip?.file !== before.chip?.file;
    const missing =
      lab === "devices"
        ? state.opened.devices.length === 0
        : lab === "memory"
          ? state.opened.mems.length === 0
          : lab === "table" && !state.table;
    if (isNew && state.opened.devices.length > 0) setLab("devices");
    else if (missing) setLab("plan");
  });

  return () => {
    clearTimeout(timer);
    stopProject();
    stopCheck();
    stopLab();
  };
}
