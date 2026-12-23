import { afterEach, beforeEach, describe, expect, it } from "vitest";

import { packProject, unpackProject } from "../requests/archive";
import { useCheckStore } from "./check-store";
import { connectStores } from "./connect-stores";
import { useLabStore } from "./lab-store";
import { useProjectStore } from "./project-store";
import { until, useMemoryStorage, useRealCore } from "./test-setup";

const COUNTER = "main chip Zaehler {\n  in an\n  out wert[8]\n  reg z[8] = 0\n  z <- z + 1 when an\n  wert = z\n}\n";

let disk: ReturnType<typeof useMemoryStorage>;
let disconnect: () => void;
const project = useProjectStore.getState;
const lab = useLabStore.getState;

beforeEach(async () => {
  useProjectStore.setState(useProjectStore.getInitialState(), true);
  useLabStore.setState(useLabStore.getInitialState(), true);
  useCheckStore.setState(useCheckStore.getInitialState(), true);
  useRealCore();
  disk = useMemoryStorage();
  disconnect = connectStores();
  await project().openNamed("Test", { "zaehler.chip": COUNTER, "teile/und.chip": "chip Und { in a, b out y\n y = a & b }\n" });
  await until(() => lab().sim !== null, "Chip geladen");
});

afterEach(() => {
  lab().close();
  disconnect();
});

describe("Projekt", () => {
  it("öffnet den Hauptchip und speichert Änderungen", async () => {
    expect(project().active).toBe("zaehler.chip");
    project().edit("zaehler.chip", COUNTER.replace("z + 1", "z + 2"));
    expect(project().unsaved).toEqual(["zaehler.chip"]);
    expect(await project().save()).toBe(true);
    expect(project().unsaved).toEqual([]);
    expect(disk.get("Test")?.files["zaehler.chip"]).toContain("z + 2");
  });

  it("legt Ordner und Dateien an, benennt um und zieht Importe nach", async () => {
    expect(await project().createFolder("", "bauteile")).toBe(true);
    expect(await project().createFile("bauteile", "oder")).toBe(true);
    expect(project().active).toBe("bauteile/oder.chip");
    expect(project().files["bauteile/oder.chip"]).toContain("chip Oder {");
    expect(project().importInto("zaehler.chip", "bauteile/oder.chip")).toBe(true);
    expect(await project().rename("bauteile", "gatter")).toBe(true);
    expect(project().files["zaehler.chip"]).toContain('import "gatter/oder"');
    expect(disk.get("Test")?.files["zaehler.chip"]).toContain('import "gatter/oder"');
    expect(project().tabs).toContain("gatter/oder.chip");
    expect(await project().rename("gatter/oder.chip", "a:b")).toBe(false);
    expect(project().error).toMatch(/Zeichen/);
    expect(await project().remove("gatter")).toBe(true);
    expect(project().active).toBe("zaehler.chip");
  });

  it("lässt sich als Archiv teilen", () => {
    const [found] = unpackProject("Test.zip", packProject("Test", project().files));
    expect(found).toEqual({ name: "Test", files: project().files });
    expect(unpackProject("x.zip", new Uint8Array([1, 2, 3]))[1]).toMatch(/kein lesbares/);
    expect(unpackProject("x.zip", packProject("..", { "a.chip": "" }))[1]).toMatch(/kein Logik-Lab-Projekt/);
  });
});

describe("Labor", () => {
  it("rechnet Takte und behält Eingänge nach einer Änderung", async () => {
    await lab().setInput(0, 1);
    await lab().step();
    await lab().step();
    expect(lab().sim?.outputs).toEqual([2]);
    project().edit("zaehler.chip", COUNTER.replace("z + 1", "z + 5"));
    await until(() => useCheckStore.getState().version === 2 && lab().sim?.ticks === 0, "neu gebaut");
    expect(lab().sim?.inputs).toEqual([1]);
    await lab().step();
    expect(lab().sim?.outputs).toEqual([5]);
  });

  it("wechselt ohne Bruch zwischen Zeitlupe und Volldampf", async () => {
    await lab().setInput(0, 1);
    for (let i = 0; i < 3; i++) await lab().step();
    expect(await lab().runFast()).toBe(true);
    await until(() => (lab().sim?.ticks ?? 0) > 1000, "Volldampf läuft");
    expect(await lab().stop()).toBe(true);
    const { sim, mode } = lab();
    expect(mode).toBe("still");
    expect(sim?.outputs[0]).toBe((sim?.ticks ?? 0) % 256);
    await lab().step();
    expect(lab().sim?.outputs[0]).toBe(((sim?.ticks ?? 0) + 1) % 256);
  });

  it("zeigt Fehler, ohne den Schaltplan zu verlieren", async () => {
    project().edit("zaehler.chip", COUNTER.replace("wert = z", "wert = w"));
    await until(() => lab().opened?.problem != null, "Fehler gemeldet");
    expect(lab().schematic?.blocks.length).toBeGreaterThan(0);
    expect(lab().sim).toBeNull();
    expect(await lab().runFast()).toBe(false);
  });

  it("wechselt mit der Datei den Chip und rechnet die Wahrheitstabelle aus", async () => {
    project().show("teile/und.chip");
    await until(() => lab().chip?.name === "Und" && lab().table !== null, "Und gezeigt");
    expect(lab().table?.map((row) => row.outputs[0])).toEqual([0, 0, 0, 1]);
  });
});
