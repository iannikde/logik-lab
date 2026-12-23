import { CompletionContext } from "@codemirror/autocomplete";
import { EditorState } from "@codemirror/state";
import { expect, it } from "vitest";

import type { ChipInfo } from "../../requests/types";
import { completeChip } from "./complete-chip";

const adder: ChipInfo = {
  name: "Addierer",
  file: "teile/addierer.chip",
  main: false,
  broken: false,
  span: null,
  params: [],
  inputs: [{ name: "a", width: 8 }],
  outputs: [
    { name: "summe", width: 8 },
    { name: "uebertrag", width: 1 },
  ],
  hasDevices: false,
  parts: [],
};

const labels = (text: string) => {
  const files = { "a.chip": text, "teile/addierer.chip": "" };
  const context = new CompletionContext(EditorState.create({ doc: text }), text.length, false);
  return completeChip(context, { path: "a.chip", files, chips: [adder] })?.options.map((option) => option.label) ?? [];
};

it("schlägt nach dem Punkt die Ausgänge des Chips vor", () => {
  expect(labels("chip A { in x out y\n  plus = Addierer(x)\n  y = plus.s")).toEqual(["summe", "uebertrag"]);
  expect(labels("chip A { in x out y\n  y = nix.")).toEqual([]);
});

it("schlägt im Import die Dateien vor", () => {
  expect(labels('import "te')).toEqual(["teile/addierer"]);
});

it("kennt Chips, Leitungen und Funktionen, aber nicht in Kommentaren", () => {
  const found = labels("chip A {\n  in schalter, b[4]\n  out y\n  y = s");
  expect(found).toEqual(expect.arrayContaining(["Addierer", "schalter", "b", "xor", "Switch"]));
  expect(labels("// s")).toEqual([]);
});

it("schweigt, sobald der Name einer Leitung fertig getippt ist", () => {
  expect(labels("chip A {\n  in schalter\n  out y\n  y = schalte")).toContain("schalter");
  expect(labels("chip A {\n  in schalter\n  out y\n  y = schalter")).toEqual([]);
});
