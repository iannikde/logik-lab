import { autocompletion, closeBrackets, closeBracketsKeymap, completionKeymap } from "@codemirror/autocomplete";
import { defaultKeymap, history, historyKeymap, indentWithTab } from "@codemirror/commands";
import { bracketMatching, indentUnit } from "@codemirror/language";
import { type Diagnostic as Lint, lintGutter, setDiagnostics } from "@codemirror/lint";
import { highlightSelectionMatches, searchKeymap } from "@codemirror/search";
import { EditorState, type Extension, RangeSet, StateEffect, StateField } from "@codemirror/state";
import {
  drawSelection,
  EditorView,
  gutter,
  GutterMarker,
  highlightActiveLine,
  highlightActiveLineGutter,
  keymap,
  lineNumbers,
} from "@codemirror/view";
import { useEffect, useRef } from "react";

import type { ChipInfo, Diagnostic, Files, Listing } from "../../requests/types";
import type { Jump } from "../../store/ui-store";
import { completeChip, type Knowledge } from "./complete-chip";
import { languageFor } from "./languages";

const look = EditorView.theme({
  "&": { height: "100%", fontSize: "14px", backgroundColor: "var(--surface)", color: "var(--foreground)" },
  ".cm-scroller": { fontFamily: "var(--font-mono)", lineHeight: "1.6" },
  ".cm-content": { padding: "12px 0", caretColor: "var(--foreground)" },
  "&.cm-focused": { outline: "none" },
  ".cm-cursor": { borderLeftColor: "var(--foreground)", borderLeftWidth: "2px" },
  ".cm-gutters": { backgroundColor: "var(--surface)", color: "var(--muted)", border: "none" },
  ".cm-activeLine, .cm-activeLineGutter": { backgroundColor: "var(--surface-muted)" },
  "&.cm-focused > .cm-scroller > .cm-selectionLayer .cm-selectionBackground, .cm-selectionBackground": {
    backgroundColor: "color-mix(in srgb, var(--action) 28%, transparent)",
  },
  ".cm-machine": { color: "var(--muted)", fontSize: "12px", padding: "0 12px 0 8px", whiteSpace: "pre" },
  ".cm-tooltip": {
    backgroundColor: "var(--surface)",
    color: "var(--foreground)",
    border: "1px solid var(--border)",
    borderRadius: "4px",
    boxShadow: "var(--shadow-float)",
    fontFamily: "var(--font-sans)",
  },
  ".cm-tooltip.cm-completionInfo": { padding: "8px 12px", maxWidth: "280px" },
  ".cm-tooltip-autocomplete > ul > li": { padding: "4px 8px" },
  ".cm-tooltip-autocomplete > ul > li[aria-selected]": { backgroundColor: "var(--action)", color: "var(--action-foreground)" },
  ".cm-completionDetail": { fontStyle: "normal", opacity: "0.75" },
  ".cm-diagnostic": { padding: "8px 12px", maxWidth: "440px", whiteSpace: "pre-wrap" },
  ".cm-diagnostic-error": { borderLeft: "3px solid var(--danger)" },
  ".cm-diagnostic-warning": { borderLeft: "3px solid var(--warning)" },
  ".cm-diagnosticAction": {
    backgroundColor: "var(--action)",
    color: "var(--action-foreground)",
    borderRadius: "4px",
    padding: "4px 12px",
    margin: "8px 0 0",
    display: "block",
    font: "inherit",
  },
  ".cm-panels": { backgroundColor: "var(--surface-muted)", color: "var(--foreground)" },
  ".cm-searchMatch": { backgroundColor: "color-mix(in srgb, var(--board-on) 45%, transparent)" },
});

const words = {
  "Go to line": "Gehe zu Zeile",
  go: "Los",
  Find: "Suchen",
  Replace: "Ersetzen",
  next: "weiter",
  previous: "zurück",
  all: "alle",
  "match case": "Groß/klein",
  "by word": "ganze Wörter",
  regexp: "Muster",
  replace: "ersetzen",
  "replace all": "alle ersetzen",
  close: "Schließen",
};

/** Maschinencode neben jeder Zeile eines Programms: So sieht der Prozessor das Programm. */
class MachineCode extends GutterMarker {
  constructor(private readonly text: string) {
    super();
  }
  override eq(other: MachineCode) {
    return other.text === this.text;
  }
  override toDOM() {
    return document.createTextNode(this.text);
  }
}

const setListing = StateEffect.define<Listing | null>();

const listingField = StateField.define<RangeSet<GutterMarker>>({
  create: () => RangeSet.empty,
  update(markers, transaction) {
    let next = markers.map(transaction.changes);
    for (const effect of transaction.effects) {
      if (!effect.is(setListing)) continue;
      const hex = (value: number | string) => Number(value).toString(16).toUpperCase().padStart(4, "0");
      const ranges = (effect.value?.listing ?? [])
        .filter(({ line }) => line >= 1 && line <= transaction.state.doc.lines)
        .map(({ line, address, words: code }) => {
          const text = `${hex(address)}  ${code.slice(0, 2).map(hex).join(" ")}${code.length > 2 ? " …" : ""}`;
          return new MachineCode(text).range(transaction.state.doc.line(line).from);
        });
      next = RangeSet.of(ranges, true);
    }
    return next;
  },
});

const machineGutter: Extension = [listingField, gutter({ class: "cm-machine", markers: (view) => view.state.field(listingField) })];

type CodeEditorProps = {
  path: string;
  text: string;
  files: Files;
  chips: ChipInfo[];
  diagnostics: Diagnostic[];
  listing: Listing | null;
  jump: Jump | null;
  onEdit: (path: string, text: string) => void;
};

/** Bindet CodeMirror ein. Rückgängig-Verlauf und Schreibmarke bleiben je Datei erhalten. */
export function CodeEditor({ path, text, files, chips, diagnostics, listing, jump, onEdit }: CodeEditorProps) {
  const host = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView | null>(null);
  const states = useRef(new Map<string, EditorState>());
  const shown = useRef<string | null>(null);
  const know = useRef<Knowledge>({ path, files, chips });
  const edit = useRef(onEdit);

  useEffect(() => {
    know.current = { path, files, chips };
    edit.current = onEdit;
  });

  useEffect(() => {
    if (!host.current) return;
    const editor = new EditorView({ parent: host.current });
    view.current = editor;
    const kept = states.current;
    return () => {
      editor.destroy();
      view.current = null;
      shown.current = null;
      kept.clear();
    };
  }, []);

  // Datei gewechselt oder von außen geändert, etwa durch eine Reparatur oder Umbenennung.
  useEffect(() => {
    const editor = view.current;
    if (!editor) return;
    if (shown.current !== path) {
      if (shown.current !== null) states.current.set(shown.current, editor.state);
      shown.current = path;
      editor.setState(states.current.get(path) ?? newState(path, text, know, edit));
    }
    const current = editor.state.doc.toString();
    if (current === text) return;
    let start = 0;
    while (start < current.length && start < text.length && current[start] === text[start]) start++;
    let end = 0;
    while (end < current.length - start && end < text.length - start && current.at(-1 - end) === text.at(-1 - end)) end++;
    editor.dispatch({ changes: { from: start, to: current.length - end, insert: text.slice(start, text.length - end) } });
  }, [path, text]);

  useEffect(() => {
    const editor = view.current;
    if (!editor) return;
    const size = editor.state.doc.length;
    const lints = diagnostics
      .filter((d) => d.span?.file === path)
      .map(({ span, severity, message, hint, fix }): Lint => {
        const from = Math.min(span?.from ?? 0, size);
        return {
          from,
          to: Math.max(from, Math.min(span?.to ?? 0, size)),
          severity,
          message: hint ? `${message}\n${hint}` : message,
          actions: fix ? [{ name: fix.label, apply: (target) => target.dispatch({ changes: { from: 0, insert: fix.insertTop } }) }] : [],
        };
      });
    editor.dispatch(setDiagnostics(editor.state, lints));
  }, [path, diagnostics]);

  useEffect(() => {
    if (path.endsWith(".asm")) view.current?.dispatch({ effects: setListing.of(listing) });
  }, [path, listing]);

  useEffect(() => {
    const editor = view.current;
    if (!editor || !jump || jump.file !== path) return;
    const size = editor.state.doc.length;
    const range = { anchor: Math.min(jump.from, size), head: Math.min(jump.to, size) };
    editor.dispatch({ selection: range, effects: EditorView.scrollIntoView(range.anchor, { y: "center" }) });
    editor.focus();
  }, [path, jump]);

  return <div ref={host} className="min-h-0 flex-1 overflow-hidden" />;
}

function newState(
  path: string,
  text: string,
  know: React.RefObject<Knowledge>,
  edit: React.RefObject<(path: string, text: string) => void>,
): EditorState {
  const chip = path.endsWith(".chip");
  return EditorState.create({
    doc: text,
    extensions: [
      look,
      EditorState.phrases.of(words),
      EditorView.contentAttributes.of({ "aria-label": `Text von ${path}` }),
      lineNumbers(),
      path.endsWith(".asm") ? machineGutter : [],
      lintGutter(),
      history(),
      drawSelection(),
      highlightActiveLine(),
      highlightActiveLineGutter(),
      highlightSelectionMatches(),
      indentUnit.of("  "),
      bracketMatching(),
      closeBrackets(),
      languageFor(path),
      path.endsWith(".md") ? EditorView.lineWrapping : [],
      autocompletion({ override: chip ? [(context) => completeChip(context, know.current)] : [], icons: false }),
      keymap.of([...closeBracketsKeymap, ...completionKeymap, ...searchKeymap, ...historyKeymap, ...defaultKeymap, indentWithTab]),
      EditorView.updateListener.of((update) => {
        if (update.docChanged) edit.current(know.current.path, update.state.doc.toString());
      }),
    ],
  });
}
