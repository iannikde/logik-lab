import { cx } from "./cx";
import { type Inline, type MarkdownBlock, parseMarkdown } from "./markdown";

/** Zeigt Aufgaben und Hilfe. Baut echte Elemente, nie HTML aus dem Text. */
export function MarkdownText({ text }: { text: string }) {
  return (
    <div className="flex max-w-prose flex-col gap-3 text-base">
      {parseMarkdown(text).map((block, index) => (
        <BlockView key={index} block={block} first={index === 0} />
      ))}
    </div>
  );
}

function BlockView({ block, first }: { block: MarkdownBlock; first: boolean }) {
  switch (block.kind) {
    case "heading": {
      const Tag = block.level === 1 ? "h2" : "h3";
      return (
        <Tag className={cx("font-semibold", block.level === 1 ? "text-xl" : "text-lg", !first && "mt-3")}>
          <InlineText parts={block.content} />
        </Tag>
      );
    }
    case "paragraph":
      return (
        <p>
          <InlineText parts={block.content} />
        </p>
      );
    case "code":
      return <pre className="overflow-x-auto rounded-md bg-surface-strong px-3 py-2 font-mono text-sm">{block.text}</pre>;
    case "list": {
      const Tag = block.ordered ? "ol" : "ul";
      return (
        <Tag className={cx("flex flex-col gap-1 pl-5", block.ordered ? "list-decimal" : "list-disc")}>
          {block.items.map((item, index) => (
            <li key={index}>
              <InlineText parts={item} />
            </li>
          ))}
        </Tag>
      );
    }
    case "table":
      return (
        <div className="overflow-x-auto">
          <table className="text-left text-sm">
            <thead>
              <tr>
                {block.head.map((cell, index) => (
                  <th key={index} scope="col" className="border-b border-border-control py-1.5 pr-5 font-semibold">
                    <InlineText parts={cell} />
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {block.rows.map((row, number) => (
                <tr key={number}>
                  {row.map((cell, index) => (
                    <td key={index} className="border-b border-border py-1.5 pr-5 align-top">
                      <InlineText parts={cell} />
                    </td>
                  ))}
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      );
  }
}

function InlineText({ parts }: { parts: Inline[] }) {
  return parts.map((part, index) => {
    if (part.kind === "strong") return <strong key={index}>{part.text}</strong>;
    if (part.kind === "code") {
      return (
        <code key={index} className="rounded-sm bg-surface-strong px-1 font-mono text-[0.92em]">
          {part.text}
        </code>
      );
    }
    return part.text;
  });
}
