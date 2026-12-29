/**
 * Markdown de GitHub (descripciones y comentarios) pintado como elementos de React: el texto
 * nunca se interpreta como HTML, los enlaces no navegan dentro de la app (la URL queda en el
 * tooltip) y las imágenes se quedan en su texto alternativo.
 */
import { memo, useMemo, type ReactNode } from "react";

const INLINE =
  /`([^`]+)`|!\[([^\]]*)\]\(([^)\s]+)\)|\[([^\]]+)\]\(([^)\s]+)\)|\*\*(.+?)\*\*|(?<!\w)__(.+?)__(?!\w)|~~(.+?)~~|\*([^*\s][^*]*?)\*|(?<!\w)_([^_\s][^_]*?)_(?!\w)/;

function inline(text: string): ReactNode[] {
  const out: ReactNode[] = [];
  let rest = text;
  while (rest) {
    const m = INLINE.exec(rest);
    if (!m) {
      out.push(rest);
      break;
    }
    if (m.index > 0) out.push(rest.slice(0, m.index));
    const [, code, alt, , label, href, bold, boldUnderscore, strike, em, emUnderscore] = m;
    const key = out.length;
    if (code !== undefined) out.push(<code key={key}>{code}</code>);
    else if (alt !== undefined) out.push(alt);
    else if (label !== undefined)
      out.push(
        <span key={key} className="md-link" title={href}>
          {inline(label)}
        </span>,
      );
    else if (bold !== undefined || boldUnderscore !== undefined) out.push(<strong key={key}>{inline(bold ?? boldUnderscore)}</strong>);
    else if (strike !== undefined) out.push(<del key={key}>{inline(strike)}</del>);
    else out.push(<em key={key}>{inline(em ?? emUnderscore)}</em>);
    rest = rest.slice(m.index + m[0].length);
  }
  return out;
}

const FENCE = /^\s*```/;
const HEADING = /^(#{1,6})\s+(.*)$/;
const RULE = /^\s*(?:-{3,}|\*{3,}|_{3,})\s*$/;
const QUOTE = /^\s*>\s?(.*)$/;
const BULLET = /^\s*[-*+]\s+(.*)$/;
const NUMBERED = /^\s*\d+[.)]\s+(.*)$/;
const TASK = /^\[([ xX])\]\s+/;

const startsBlock = (line: string) => FENCE.test(line) || HEADING.test(line) || RULE.test(line) || QUOTE.test(line) || BULLET.test(line) || NUMBERED.test(line);

const taskText = (item: string) => item.replace(TASK, (_, mark: string) => (mark === " " ? "☐ " : "☑ "));

function blocks(text: string): ReactNode[] {
  const lines = text.replace(/\r\n?/g, "\n").split("\n");
  const out: ReactNode[] = [];
  let i = 0;
  const run = (re: RegExp) => {
    const items: string[] = [];
    for (let m = re.exec(lines[i] ?? ""); i < lines.length && m; m = re.exec(lines[++i] ?? "")) items.push(m[1]);
    return items;
  };
  while (i < lines.length) {
    const line = lines[i];
    const key = out.length;
    if (!line.trim()) {
      i++;
    } else if (FENCE.test(line)) {
      const code: string[] = [];
      for (i++; i < lines.length && !FENCE.test(lines[i]); i++) code.push(lines[i]);
      i++;
      out.push(
        <pre key={key}>
          <code>{code.join("\n")}</code>
        </pre>,
      );
    } else if (HEADING.test(line)) {
      const [, hashes, title] = HEADING.exec(line)!;
      const Tag = `h${Math.min(hashes.length + 1, 6)}` as "h2";
      out.push(<Tag key={key}>{inline(title.trim())}</Tag>);
      i++;
    } else if (RULE.test(line)) {
      out.push(<hr key={key} />);
      i++;
    } else if (QUOTE.test(line)) {
      out.push(<blockquote key={key}>{inline(run(QUOTE).join(" "))}</blockquote>);
    } else if (BULLET.test(line) || NUMBERED.test(line)) {
      const ordered = NUMBERED.test(line);
      const items = run(ordered ? NUMBERED : BULLET);
      const List = ordered ? "ol" : "ul";
      out.push(
        <List key={key}>
          {items.map((item, n) => (
            <li key={n}>{inline(taskText(item))}</li>
          ))}
        </List>,
      );
    } else {
      const paragraph: string[] = [];
      for (; i < lines.length && lines[i].trim() && (paragraph.length === 0 || !startsBlock(lines[i])); i++) paragraph.push(lines[i].trim());
      out.push(<p key={key}>{inline(paragraph.join(" "))}</p>);
    }
  }
  return out;
}

/** Markdown de GitHub: el texto solo se vuelve a analizar si cambia. */
export const Markdown = memo(function Markdown({ text }: { text: string }) {
  const content = useMemo(() => blocks(text), [text]);
  return <div className="markdown">{content}</div>;
});
