import type { ReactNode } from "react";

type Block =
  | { kind: "code"; language: string; value: string }
  | { kind: "heading"; level: number; value: string }
  | { kind: "list"; ordered: boolean; items: string[] }
  | { kind: "table"; rows: string[][] }
  | { kind: "paragraph"; value: string };

function parseBlocks(source: string): Block[] {
  const lines = source.replace(/\r\n?/g, "\n").split("\n");
  const blocks: Block[] = [];
  let index = 0;
  while (index < lines.length) {
    const line = lines[index]!;
    if (!line.trim()) { index += 1; continue; }
    const fence = /^\s*```\s*([\w.+-]*)\s*$/.exec(line);
    if (fence) {
      index += 1;
      const code: string[] = [];
      while (index < lines.length && !/^\s*```\s*$/.test(lines[index]!)) code.push(lines[index++]!);
      if (index < lines.length) index += 1;
      blocks.push({ kind: "code", language: fence[1] ?? "", value: code.join("\n") });
      continue;
    }
    const heading = /^(#{1,6})\s+(.+)$/.exec(line);
    if (heading) { blocks.push({ kind: "heading", level: heading[1]!.length, value: heading[2]! }); index += 1; continue; }
    const isTable = line.includes("|") && index + 1 < lines.length && /^\s*\|?\s*:?-{3,}/.test(lines[index + 1]!);
    if (isTable) {
      const rows = [splitCells(line)];
      index += 2;
      while (index < lines.length && lines[index]!.includes("|")) rows.push(splitCells(lines[index++]!));
      blocks.push({ kind: "table", rows });
      continue;
    }
    const listMatch = /^\s*(?:([-+*])|(\d+[.)]))\s+(.+)$/.exec(line);
    if (listMatch) {
      const ordered = Boolean(listMatch[2]);
      const items: string[] = [];
      while (index < lines.length) {
        const item = /^\s*(?:([-+*])|(\d+[.)]))\s+(.+)$/.exec(lines[index]!);
        if (!item || Boolean(item[2]) !== ordered) break;
        items.push(item[3]!);
        index += 1;
      }
      blocks.push({ kind: "list", ordered, items });
      continue;
    }
    const paragraph = [line.trim()];
    index += 1;
    while (index < lines.length && lines[index]!.trim() && !/^\s*```/.test(lines[index]!) && !/^#{1,6}\s/.test(lines[index]!) && !/^\s*(?:[-+*]|\d+[.)])\s+/.test(lines[index]!)) paragraph.push(lines[index++]!.trim());
    blocks.push({ kind: "paragraph", value: paragraph.join(" ") });
  }
  return blocks;
}

function splitCells(line: string): string[] {
  return line.trim().replace(/^\|/, "").replace(/\|$/, "").split("|").map((cell) => cell.trim());
}

function inline(value: string): ReactNode[] {
  const parts = value.split(/(`[^`]+`|\*\*[^*]+\*\*|__[^_]+__|\*[^*]+\*|_[^_]+_)/g);
  return parts.map((part, index) => {
    if (part.startsWith("`") && part.endsWith("`")) return <code key={index}>{part.slice(1, -1)}</code>;
    if ((part.startsWith("**") && part.endsWith("**")) || (part.startsWith("__") && part.endsWith("__"))) return <strong key={index}>{part.slice(2, -2)}</strong>;
    if ((part.startsWith("*") && part.endsWith("*")) || (part.startsWith("_") && part.endsWith("_"))) return <em key={index}>{part.slice(1, -1)}</em>;
    return part;
  });
}

export function MarkdownContent({ source }: { source: string }) {
  const blocks = parseBlocks(source);
  return <div className="markdown-content">{blocks.map((block, index) => {
    if (block.kind === "code") return <pre className="markdown-code" key={index} data-language={block.language || undefined}><code>{block.value}</code></pre>;
    if (block.kind === "heading") {
      const Heading = `h${Math.min(block.level + 2, 6)}` as "h3" | "h4" | "h5" | "h6";
      return <Heading key={index}>{inline(block.value)}</Heading>;
    }
    if (block.kind === "list") {
      const List = block.ordered ? "ol" : "ul";
      return <List key={index}>{block.items.map((item, itemIndex) => <li key={`${index}-${itemIndex}`}>{inline(item)}</li>)}</List>;
    }
    if (block.kind === "table") return <div className="markdown-table-wrap" key={index}><table><thead><tr>{(block.rows[0] ?? []).map((cell, cellIndex) => <th key={cellIndex}>{inline(cell)}</th>)}</tr></thead><tbody>{block.rows.slice(1).filter((row) => !row.every((cell) => /^:?-{3,}:?$/.test(cell))).map((row, rowIndex) => <tr key={rowIndex}>{row.map((cell, cellIndex) => <td key={cellIndex}>{inline(cell)}</td>)}</tr>)}</tbody></table></div>;
    return <p key={index}>{inline(block.value)}</p>;
  })}</div>;
}
