import type { SentenceRange } from "#lib/projects/types.js";

/** A paragraph of the script: what a Studio card shows and edits. A blank line separates them. */
export interface Block {
  index: number;
  from: number;
  to: number;
  text: string;
}

/** A chapter of the Studio: its heading block (none before the first heading) and its other blocks. */
export interface ChapterBlocks {
  title: string | null;
  heading: Block | null;
  blocks: Block[];
}

const BREAK = /\n[^\S\n]*\n\s*/g;

/** The script's paragraphs with where each sits, the way Rust splits them. */
export function scriptBlocks(script: string): Block[] {
  const blocks: Block[] = [];
  let start = 0;
  const push = (end: number) => {
    const raw = script.slice(start, end);
    const lead = raw.length - raw.trimStart().length;
    const text = raw.trim();
    if (text) blocks.push({ index: blocks.length, from: start + lead, to: start + lead + text.length, text });
  };
  for (const match of script.matchAll(BREAK)) {
    push(match.index);
    start = match.index + match[0].length;
  }
  push(script.length);
  return blocks;
}

/**
 * The script by chapter: each heading block that matches the next chapter title starts one.
 * Text before the first heading is a chapter without a title; a script without headings is one chapter.
 */
export function chapterBlocks(blocks: Block[], titles: string[]): ChapterBlocks[] {
  const chapters: ChapterBlocks[] = [];
  let next = 0;
  for (const block of blocks) {
    // Titles are found in order; one whose heading was removed is skipped.
    const found = titles.findIndex((title, index) => index >= next && title.trim() === block.text);
    if (found >= 0) {
      chapters.push({ title: block.text, heading: block, blocks: [] });
      next = found + 1;
    } else if (chapters.length === 0) {
      chapters.push({ title: null, heading: null, blocks: [block] });
    } else {
      chapters[chapters.length - 1].blocks.push(block);
    }
  }
  return chapters.length > 0 ? chapters : [{ title: null, heading: null, blocks: [] }];
}

/** The sentences inside a block, by their place in the script. */
export function blockSentences(block: Pick<Block, "from" | "to">, ranges: SentenceRange[]) {
  return ranges.filter((range) => range.from >= block.from && range.to <= block.to);
}

/** The script with one stretch replaced. */
export function replaceText(script: string, from: number, to: number, text: string) {
  return script.slice(0, from) + text + script.slice(to);
}

/** The script with a paragraph added after `at` (a position in it), or at the end. */
export function insertParagraph(script: string, text: string, at = script.length) {
  const before = script.slice(0, at).trimEnd();
  const after = script.slice(at).trimStart();
  return [before, text, after].filter((part) => part !== "").join("\n\n");
}

/** A chapter name the project does not use yet, such as "Chapter 3". */
export function newChapterTitle(titles: string[], name: (number: number) => string) {
  const taken = new Set(titles.map((title) => title.trim()));
  let number = titles.length + 1;
  while (taken.has(name(number))) number += 1;
  return name(number);
}

/** The script without a stretch, joining what was either side with one blank line. */
export function removeText(script: string, from: number, to: number) {
  const before = script.slice(0, from).trimEnd();
  const after = script.slice(to).trimStart();
  return before && after ? `${before}

${after}` : before || after;
}

/** A stretch of text to mark, such as a sentence, a respelled word or the word being spoken. */
export interface Mark {
  from: number;
  to: number;
  mark: string;
}

/** A piece of text and the marks covering all of it. */
export interface Piece {
  text: string;
  from: number;
  marks: string[];
}

/** Cuts text at every mark's ends, so each piece can be drawn with the marks it lies under. */
export function markPieces(text: string, marks: Mark[]): Piece[] {
  const cuts = new Set([0, text.length]);
  for (const { from, to } of marks) {
    cuts.add(Math.max(0, Math.min(from, text.length)));
    cuts.add(Math.max(0, Math.min(to, text.length)));
  }
  const points = [...cuts].sort((a, b) => a - b);
  return points.slice(0, -1).flatMap((from, index) => {
    const to = points[index + 1];
    if (to <= from) return [];
    const covering = marks.filter((mark) => mark.from <= from && mark.to >= to).map(({ mark }) => mark);
    return [{ text: text.slice(from, to), from, marks: covering }];
  });
}

/** Where a regular expression matches in text, as marks. */
export function patternMarks(text: string, pattern: RegExp | null, mark: (found: string) => string): Mark[] {
  if (!pattern) return [];
  return [...text.matchAll(pattern)].map((found) => ({
    from: found.index,
    to: found.index + found[0].length,
    mark: mark(found[0]),
  }));
}

/** Where a paragraph inserted at `at` begins in the script `insertParagraph` returns. */
export function paragraphStart(script: string, at: number) {
  const before = script.slice(0, at).trimEnd();
  return before ? before.length + 2 : 0;
}

/** Where the last paragraph of a text starts, for the card the caret ends up in after a paste. */
export function lastParagraph(text: string) {
  let start = 0;
  for (const match of text.matchAll(BREAK)) start = match.index + match[0].length;
  return start;
}
