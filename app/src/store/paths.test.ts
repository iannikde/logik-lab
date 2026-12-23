import { describe, expect, it } from "vitest";

import { addImport, freeName, importPath, moveFiles, nameProblem, resolveImport, withEnding } from "./paths";

const files = {
  "haupt.chip": 'import "teile/gatter"\nimport "teile/rechnen/addierer.chip"\n\nmain chip A {}',
  "teile/gatter.chip": "chip Und {}",
  "teile/rechnen/addierer.chip": 'import "../gatter"\nchip Addierer {}',
  "teile/rechnen/alu.chip": 'import "addierer"\nimport "teile/gatter"\nchip Alu {}',
  "notiz.md": 'import "teile/gatter"',
};

describe("Importe", () => {
  it("sucht erst neben der Datei, dann ab dem Projektordner", () => {
    expect(resolveImport(files, "teile/rechnen/alu.chip", "addierer")).toBe("teile/rechnen/addierer.chip");
    expect(resolveImport(files, "teile/rechnen/alu.chip", "teile/gatter")).toBe("teile/gatter.chip");
    expect(resolveImport(files, "haupt.chip", "gibtsnicht")).toBeNull();
  });

  it("zieht beim Umbenennen eines Ordners alle Importe nach", () => {
    const moved = moveFiles(files, "teile", "bausteine");
    expect(moved["haupt.chip"]).toBe('import "bausteine/gatter"\nimport "bausteine/rechnen/addierer"\n\nmain chip A {}');
    expect(moved["bausteine/rechnen/addierer.chip"]).toBe(files["teile/rechnen/addierer.chip"]);
    expect(moved["bausteine/rechnen/alu.chip"]).toBe('import "addierer"\nimport "bausteine/gatter"\nchip Alu {}');
    expect(moved["notiz.md"]).toBe(files["notiz.md"]);
  });

  it("repariert Importe auch, wenn die einbindende Datei selbst umzieht", () => {
    const moved = moveFiles(files, "teile/rechnen/alu.chip", "alu.chip");
    expect(moved["alu.chip"]).toBe('import "teile/rechnen/addierer"\nimport "teile/gatter"\nchip Alu {}');
  });

  it("fügt einen Import nur ein, wenn er fehlt", () => {
    expect(addImport(files, "haupt.chip", "teile/gatter.chip")).toBeNull();
    expect(addImport(files, "haupt.chip", "teile/rechnen/alu.chip")).toContain('addierer.chip"\nimport "teile/rechnen/alu"\n');
    expect(addImport(files, "teile/gatter.chip", "haupt.chip")).toBe('import "haupt"\n\nchip Und {}');
    expect(importPath(files, "teile/rechnen/alu.chip", "teile/rechnen/addierer.chip")).toBe("addierer");
  });
});

describe("Namen", () => {
  it("lehnt leere, doppelte und verbotene Namen ab", () => {
    expect(nameProblem(" ", [])).toMatch(/leer/);
    expect(nameProblem("a/b", [])).toMatch(/Zeichen/);
    expect(nameProblem("Und.chip", ["und.chip"])).toMatch(/schon/);
    expect(nameProblem("oder.chip", ["und.chip"])).toBeNull();
  });

  it("ergänzt Endung und Nummer", () => {
    expect(withEnding("und")).toBe("und.chip");
    expect(withEnding("start.asm")).toBe("start.asm");
    expect(freeName("neu", ".chip", ["neu.chip", "NEU-2.chip"])).toBe("neu-3.chip");
  });
});
