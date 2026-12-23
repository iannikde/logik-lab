import { HighlightStyle, StreamLanguage, type StreamParser, syntaxHighlighting } from "@codemirror/language";
import type { Extension } from "@codemirror/state";
import { tags } from "@lezer/highlight";

import { endingOf } from "../../store/paths";

export const KEYWORDS = "import main chip test in out wire reg mem from for if else match when".split(" ");
export const DEVICES = ["Screen", "TextScreen", "Keyboard", "Mouse", "Clock", "Button", "Switch", "Lamp", "Display"];
export const FUNCTIONS: Record<string, string> = {
  and: "1, wenn alle Eingänge 1 sind",
  or: "1, wenn mindestens ein Eingang 1 ist",
  xor: "1, wenn die Eingänge verschieden sind",
  nand: "0 nur dann, wenn alle Eingänge 1 sind",
  nor: "1 nur dann, wenn alle Eingänge 0 sind",
  xnor: "1, wenn die Eingänge gleich sind",
  not: "macht aus 1 eine 0 und umgekehrt",
  all: "1, wenn jedes Bit 1 ist",
  any: "1, wenn irgendein Bit 1 ist",
  parity: "1, wenn eine ungerade Zahl von Bits 1 ist",
  extend: "extend(x, breite) füllt links mit Nullen auf",
  signExtend: "signExtend(x, breite) füllt links mit dem Vorzeichen auf",
  repeat: "repeat(x, anzahl) legt x mehrmals hintereinander",
  shiftSigned: "schiebt nach rechts und behält das Vorzeichen",
  lessSigned: "vergleicht als Zahlen mit Vorzeichen",
  log2: "wie viele Bits eine Adresse braucht",
};

const words = new Set(KEYWORDS);
const calls = new Set([...Object.keys(FUNCTIONS), "concat"]);

const chip: StreamParser<null> = {
  startState: () => null,
  token(stream) {
    if (stream.eatSpace()) return null;
    if (stream.match("//")) {
      stream.skipToEnd();
      return "comment";
    }
    if (stream.match(/^"[^"]*"?/)) return "string";
    if (stream.match(/^(0x[\da-f_]+|0b[01_]+|\d[\d_]*)/i)) return "number";
    const word = stream.match(/^[\p{L}_][\p{L}\p{N}_]*/u) as RegExpMatchArray | null;
    if (word) {
      if (words.has(word[0])) return "keyword";
      if (calls.has(word[0]) && stream.peek() === "(") return "function";
      return /^\p{Lu}/u.test(word[0]) ? "typeName" : null;
    }
    if (stream.match(/^(<-|=>|\+\+|\.\.|<<|>>|[=!<>]=|[&|^~+\-*?:=<>])/)) return "operator";
    stream.next();
    return null;
  },
  languageData: { commentTokens: { line: "//" }, closeBrackets: { brackets: ["(", "[", "{", '"'] } },
};

const asm: StreamParser<null> = {
  startState: () => null,
  token(stream) {
    if (stream.eatSpace()) return null;
    if (stream.match(/^(;|\/\/)/)) {
      stream.skipToEnd();
      return "comment";
    }
    if (stream.match(/^"(\\.|[^"])*"?/) || stream.match(/^'(\\.|[^'])'?/)) return "string";
    if (stream.match(/^(0x[\da-f_]+|0b[01_]+|\d[\d_]*)/i)) return "number";
    if (stream.match(/^\.[a-z]+/i)) return "keyword";
    if (stream.match(/^[\p{L}_][\p{L}\p{N}_]*:/u)) return "typeName";
    const start =
      stream.string
        .slice(0, stream.pos)
        .replace(/^\s*[\p{L}\p{N}_]+:/u, "")
        .trim() === "";
    if (stream.match(/^[\p{L}_][\p{L}\p{N}_]*/u)) return start ? "keyword" : null;
    stream.next();
    return null;
  },
  languageData: { commentTokens: { line: ";" } },
};

const colors = HighlightStyle.define([
  { tag: tags.keyword, color: "var(--code-keyword)", fontWeight: "600" },
  { tag: tags.typeName, color: "var(--code-name)" },
  { tag: tags.function(tags.variableName), color: "var(--code-keyword)" },
  { tag: tags.number, color: "var(--code-number)" },
  { tag: tags.string, color: "var(--code-string)" },
  { tag: tags.comment, color: "var(--code-comment)", fontStyle: "italic" },
  { tag: tags.operator, color: "var(--muted)" },
]);

const functionTable = { function: tags.function(tags.variableName) };
const chipLanguage = StreamLanguage.define({ ...chip, tokenTable: functionTable });
const asmLanguage = StreamLanguage.define(asm);

export function languageFor(path: string): Extension {
  const ending = endingOf(path);
  const language = ending === "chip" ? chipLanguage : ending === "asm" || ending === "isa" ? asmLanguage : [];
  return [language, syntaxHighlighting(colors)];
}
