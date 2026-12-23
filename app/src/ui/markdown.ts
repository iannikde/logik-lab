/** Die kleine Auswahl an Markdown, die Aufgaben und Hilfeseiten brauchen. */

export type Inline = { kind: "text" | "strong" | "code"; text: string };

export type MarkdownBlock =
  | { kind: "heading"; level: number; content: Inline[] }
  | { kind: "paragraph"; content: Inline[] }
  | { kind: "code"; text: string }
  | { kind: "list"; ordered: boolean; items: Inline[][] }
  | { kind: "table"; head: Inline[][]; rows: Inline[][][] };

export function parseInline(text: string): Inline[] {
  const parts: Inline[] = [];
  let last = 0;
  for (const found of text.matchAll(/`([^`]+)`|\*\*([^*]+)\*\*/g)) {
    if (found.index > last) parts.push({ kind: "text", text: text.slice(last, found.index) });
    parts.push(found[1] === undefined ? { kind: "strong", text: found[2] ?? "" } : { kind: "code", text: found[1] });
    last = found.index + found[0].length;
  }
  if (last < text.length) parts.push({ kind: "text", text: text.slice(last) });
  return parts;
}

/** Striche innerhalb von Code trennen keine Spalten. */
const cells = (line: string) =>
  line
    .trim()
    .replace(/^\||\|$/g, "")
    .split(/(?<!\\)\|/)
    .map((cell) => parseInline(cell.trim().replaceAll("\\|", "|")));

const ITEM = /^\s*(?:[-*]|(\d+)\.)\s+(.*)$/;
const startsBlock = (line: string) => /^(#{1,4}\s|```|\|)/.test(line) || ITEM.test(line);

export function parseMarkdown(source: string): MarkdownBlock[] {
  const lines = source.split("\n");
  const blocks: MarkdownBlock[] = [];
  let at = 0;
  /** Nimmt Zeilen, solange die Bedingung gilt. */
  const take = (accept: (line: string) => boolean) => {
    const taken: string[] = [];
    while (at < lines.length && accept(lines[at] ?? "")) taken.push(lines[at++] ?? "");
    return taken;
  };

  while (at < lines.length) {
    const line = lines[at] ?? "";
    const heading = /^(#{1,4})\s+(.*)$/.exec(line);
    if (!line.trim()) {
      at++;
    } else if (heading) {
      at++;
      blocks.push({ kind: "heading", level: (heading[1] ?? "#").length, content: parseInline(heading[2] ?? "") });
    } else if (line.startsWith("```")) {
      at++;
      blocks.push({ kind: "code", text: take((next) => !next.startsWith("```")).join("\n") });
      at++;
    } else if (line.startsWith("|")) {
      const [head = "", , ...rows] = take((next) => next.startsWith("|"));
      blocks.push({ kind: "table", head: cells(head), rows: rows.map(cells) });
    } else if (ITEM.test(line)) {
      const items: string[] = [];
      for (const next of take((l) => ITEM.test(l) || /^\s+\S/.test(l))) {
        const item = ITEM.exec(next);
        if (item) items.push(item[2] ?? "");
        else items[items.length - 1] += ` ${next.trim()}`;
      }
      blocks.push({ kind: "list", ordered: ITEM.exec(line)?.[1] !== undefined, items: items.map(parseInline) });
    } else {
      at++;
      const text = [line, ...take((next) => Boolean(next.trim()) && !startsBlock(next))];
      blocks.push({ kind: "paragraph", content: parseInline(text.join(" ")) });
    }
  }
  return blocks;
}
