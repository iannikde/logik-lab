import {
  type Completion,
  type CompletionContext,
  type CompletionResult,
  insertCompletionText,
  snippetCompletion,
} from "@codemirror/autocomplete";
import type { EditorView } from "@codemirror/view";

import type { ChipInfo, Files, Port } from "../../requests/types";
import { importChange, importPath } from "../../store/paths";
import { FUNCTIONS, KEYWORDS } from "./languages";

export type Knowledge = { path: string; files: Files; chips: ChipInfo[] };

const portText = ({ name, width }: Port) => (width === 1 ? name : `${name}[${width}]`);

/** „a, b → summe, uebertrag“ */
export const describeChip = (chip: ChipInfo) =>
  `${chip.inputs.map(portText).join(", ") || "–"} → ${chip.outputs.map(portText).join(", ") || "–"}`;

const deviceSnippets = [
  ["Switch", 'Switch("${Name}")', "Schalter, der anbleibt. Ausgang: on"],
  ["Button", 'Button("${Name}")', "Taster, solange gedrückt. Ausgang: on"],
  ["Lamp", 'Lamp(${an}, "${Name}")', "Lampe"],
  ["Display", 'Display(${wert}, "${Name}")', "Zahlenanzeige"],
  ["Screen", "Screen(${64}, ${48}, source: ${bild})", "Bildschirm aus Bildpunkten, liest aus einem Speicher"],
  ["TextScreen", "TextScreen(${40}, ${25}, source: ${ram}, start: ${0})", "Bildschirm aus Zeichen, liest aus einem Speicher"],
  ["Keyboard", "Keyboard()", "Tastatur. Ausgänge: code, count, down"],
  ["Mouse", "Mouse()", "Maus. Ausgänge: x, y, down"],
  ["Clock", "Clock()", "Echte Zeit. Ausgänge: ms, seconds"],
] as const;

const templates = [
  ["chip", "chip ${Name} {\n  in ${a}\n  out ${y}\n\n  ${y} = ${a}\n}", "neuer Chip"],
  ["test", "test ${Chip} {\n  ${a} | ${y}\n  ${0} | ${0}\n}", "Wahrheitstabelle zum Prüfen"],
  ["for", "for i in 0..${7} {\n  ${}\n}", "wiederholt Bauteile"],
  ["match", "match ${wahl} {\n  ${0} => ${a}\n  else => ${b}\n}", "wählt nach einem Wert aus"],
  ["reg", "reg ${name}[${8}] = ${0}", "merkt sich einen Wert bis zum nächsten Takt"],
  ["mem", "mem ${name}[${256}][${8}]", "Speicher mit vielen Zellen"],
] as const;

/** Setzt den Chip mit seinen Eingängen ein und importiert dessen Datei, falls nötig. */
function insertChip(chip: ChipInfo, know: Knowledge) {
  return (view: EditorView, _completion: Completion, from: number, to: number) => {
    const text = `${chip.name}(${chip.inputs.map((port) => `${port.name}: ${port.name}`).join(", ")})`;
    view.dispatch(insertCompletionText(view.state, text, from, to));
    const files = { ...know.files, [know.path]: view.state.doc.toString() };
    const change = importChange(files, know.path, chip.file);
    if (change) view.dispatch({ changes: { from: change.at, insert: change.insert } });
  };
}

/** Schlägt vor, was an dieser Stelle sinnvoll ist. */
export function completeChip(context: CompletionContext, know: Knowledge): CompletionResult | null {
  const line = context.state.doc.lineAt(context.pos);
  const before = line.text.slice(0, context.pos - line.from);

  const importing = /^\s*import\s+"([^"]*)$/.exec(before);
  if (importing) {
    const paths = Object.keys(know.files).filter((path) => path.endsWith(".chip") && path !== know.path);
    const options = paths.map((path) => ({ label: importPath(know.files, know.path, path), detail: path, type: "text" }));
    return { from: context.pos - (importing[1] ?? "").length, options, validFor: /^[^"]*$/ };
  }
  if (before.includes("//")) return null;

  const field = /([\p{L}_][\p{L}\p{N}_]*)\.([\p{L}\p{N}_]*)$/u.exec(before);
  if (field) {
    const made = new RegExp(`(?:^|[^\\p{L}\\p{N}_])${field[1]}\\s*=\\s*([\\p{L}\\p{N}_]+)`, "u").exec(context.state.doc.toString());
    const chip = know.chips.find((c) => c.name === made?.[1]);
    if (!chip) return null;
    const options = chip.outputs.map((port) => ({ label: port.name, detail: `${port.width} Bit`, type: "property" }));
    return { from: context.pos - (field[2] ?? "").length, options };
  }

  const word = context.matchBefore(/[\p{L}_][\p{L}\p{N}_]*/u);
  if (!word && !context.explicit) return null;
  const names = new Set<string>();
  for (const found of context.state.doc.toString().matchAll(/^\s*(?:in|out|wire|reg|mem)\s+([^=/{}]+)/gmu)) {
    for (const name of (found[1] ?? "").matchAll(/([\p{L}_][\p{L}\p{N}_]*)\s*(?:\[[^\]]*\])*/gu)) if (name[1]) names.add(name[1]);
  }
  // Ist der Name schon fertig getippt, gibt es nichts mehr vorzuschlagen. Enter macht dann wieder eine neue Zeile.
  if (word && names.has(word.text) && !context.explicit) return null;
  const known = new Set(know.chips.map((chip) => chip.name));
  const options: Completion[] = [
    ...know.chips
      .filter((chip) => !chip.main)
      .map((chip) => ({
        label: chip.name,
        detail: describeChip(chip),
        info: `aus ${chip.file}`,
        type: "class",
        apply: insertChip(chip, know),
        boost: 2,
      })),
    ...deviceSnippets
      .filter(([label]) => !known.has(label))
      .map(([label, text, info]) => snippetCompletion(text, { label, detail: "Gerät", info, type: "interface" })),
    ...templates.map(([label, text, detail]) => snippetCompletion(text, { label, detail, type: "keyword" })),
    ...KEYWORDS.filter((label) => !templates.some(([name]) => name === label)).map((label) => ({ label, type: "keyword" })),
    ...Object.entries(FUNCTIONS).map(([label, info]) => ({ label, info, detail: "Funktion", type: "function" })),
    ...[...names].filter((label) => !KEYWORDS.includes(label)).map((label) => ({ label, type: "variable", boost: 1 })),
  ];
  return { from: word?.from ?? context.pos, options, validFor: (text) => /^[\p{L}\p{N}_]*$/u.test(text) && !names.has(text) };
}
