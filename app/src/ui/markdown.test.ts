import { expect, it } from "vitest";

import { parseInline, parseMarkdown } from "./markdown";

it("liest Überschriften, Absätze, Listen, Code und Tabellen", () => {
  const text =
    "# Titel\nEin Satz\nmit **Kern**.\n\n- eins\n  weiter\n- zwei\n\n```\na = b | c\n```\n| a | `x \\| y` |\n|---|---|\n| 1 | 2 |";
  const blocks = parseMarkdown(text);
  expect(blocks.map((block) => block.kind)).toEqual(["heading", "paragraph", "list", "code", "table"]);
  expect(blocks[2]).toMatchObject({ ordered: false, items: [[{ text: "eins weiter" }], [{ text: "zwei" }]] });
  expect(blocks[3]).toEqual({ kind: "code", text: "a = b | c" });
  expect(blocks[4]).toMatchObject({
    head: [[{ text: "a" }], [{ kind: "code", text: "x | y" }]],
    rows: [[[{ text: "1" }], [{ text: "2" }]]],
  });
});

it("trennt fett und Code im Satz", () => {
  expect(parseInline("a `b` **c**").map((part) => part.kind)).toEqual(["text", "code", "text", "strong"]);
});
