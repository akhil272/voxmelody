/** A script made from a file, and the headings it had, kept as chapter markers. */
export interface ImportedScript {
  script: string;
  headings: string[];
}

const HEADING = /^ {0,3}(#{1,6})\s+(.*?)\s*#*\s*$/;
const LIST_ITEM = /^\s*(?:[-*+]|\d{1,9}[.)])\s+(.*)$/;
const RULE_LINE = /^\s*(?:[-*_=]\s*){3,}$/;
const FENCE = /^\s*(```|~~~)/;
const TABLE_DIVIDER = /^\s*\|?\s*:?-{3,}:?\s*(?:\|\s*:?-{3,}:?\s*)*\|?\s*$/;
const ENDS_SENTENCE = /[.!?…:;।。！？]["'”’)\]]*$/u;

/** Emphasis, links, images, code and tags removed, keeping the words. */
function plainInline(line: string) {
  return line
    .replace(/!\[([^\]]*)\]\([^)]*\)/g, "")
    .replace(/\[([^\]]+)\]\([^)]*\)/g, "$1")
    .replace(/\[([^\]]+)\]\[[^\]]*\]/g, "$1")
    .replace(/<https?:[^>]+>/g, "")
    .replace(/<\/?[A-Za-z][^>]*>/g, "")
    .replace(/`([^`]+)`/g, "$1")
    .replace(/(\*\*|__)(?=\S)(.+?)(?<=\S)\1/g, "$2")
    .replace(/~~(?=\S)(.+?)(?<=\S)~~/g, "$1")
    .replace(/(?<![\p{L}\p{N}*])\*(?=\S)(.+?)(?<=\S)\*(?![\p{L}\p{N}*])/gu, "$1")
    .replace(/(?<![\p{L}\p{N}_])_(?=\S)(.+?)(?<=\S)_(?![\p{L}\p{N}_])/gu, "$1")
    .replace(/\\([\\`*_{}[\]()#+\-.!>|])/g, "$1")
    .replace(/[ \t]+/g, " ")
    .trim();
}

/** A list item reads as its own sentence. */
function asSentence(text: string) {
  return text && !ENDS_SENTENCE.test(text) ? `${text}.` : text;
}

/** Plain text with Windows line ends made plain, and trailing spaces gone. */
export function textToScript(text: string): ImportedScript {
  const script = text
    .replace(/^\uFEFF/, "")
    .replace(/\r\n?/g, "\n")
    .split("\n")
    .map((line) => line.trimEnd())
    .join("\n")
    .replace(/\n{3,}/g, "\n\n")
    .trim();
  return { script, headings: [] };
}

/**
 * Markdown as a script: headings become their own paragraphs, list items their own sentences,
 * table rows lists of cells; emphasis, links, images, code blocks and front matter are removed.
 * Lines of a paragraph are joined, since a line end closes a sentence in the editor.
 */
export function markdownToScript(markdown: string): ImportedScript {
  const lines = textToScript(markdown).script.split("\n");
  if (lines[0]?.trim() === "---") {
    const end = lines.findIndex((line, index) => index > 0 && line.trim() === "---");
    if (end > 0) lines.splice(0, end + 1);
  }
  const paragraphs: string[] = [];
  const headings: string[] = [];
  let current: string[] = [];
  let fenced = false;
  const close = () => {
    if (current.length > 0) paragraphs.push(current.join(" "));
    current = [];
  };
  for (const line of lines) {
    if (FENCE.test(line)) {
      fenced = !fenced;
      close();
      continue;
    }
    if (fenced) continue;
    const heading = HEADING.exec(line);
    if (heading) {
      close();
      const text = plainInline(heading[2]);
      if (text) {
        paragraphs.push(text);
        headings.push(text);
      }
      continue;
    }
    if (TABLE_DIVIDER.test(line)) continue;
    if (!line.trim() || RULE_LINE.test(line)) {
      close();
      continue;
    }
    const item = LIST_ITEM.exec(line);
    if (item) {
      // Each item stays on its own line, so it is its own sentence.
      const text = asSentence(plainInline(item[1]));
      if (text) current.push(`${current.length > 0 ? "\n" : ""}${text}`);
      continue;
    }
    let text = line.replace(/^\s*(?:>\s?)+/, "");
    if (/^\s*\|.*\|\s*$/.test(text)) {
      // Each row stays on its own line, like a list item.
      text = asSentence(
        text
          .trim()
          .slice(1, -1)
          .split("|")
          .map((cell) => plainInline(cell))
          .filter(Boolean)
          .join(", "),
      );
      if (text) current.push(`${current.length > 0 ? "\n" : ""}${text}`);
      continue;
    } else {
      text = plainInline(text);
    }
    if (text) current.push(text);
  }
  close();
  const script = paragraphs
    .map((paragraph) => paragraph.replace(/ \n/g, "\n"))
    .filter(Boolean)
    .join("\n\n");
  return { script, headings };
}

/** Reads a script from a file's name and text; null for a kind that cannot be imported. */
export function importScript(name: string, text: string): ImportedScript | null {
  const extension = name.toLowerCase().split(".").pop() ?? "";
  if (["md", "markdown", "mdown", "mkd"].includes(extension)) return markdownToScript(text);
  if (extension === "txt" || extension === "text") return textToScript(text);
  return null;
}
