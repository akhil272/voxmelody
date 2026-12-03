import type { Sentence, SentenceState } from "#lib/projects/types.js";
import { worstState } from "./sentences.js";
import { countWords } from "./script.js";

/** A chapter found in an imported book, and how many words it holds. */
export interface FoundChapter {
  title: string;
  words: number;
}

/** Each heading of an imported script with the words up to the next one; text before the first is left out. */
export function foundChapters(script: string, headings: string[]): FoundChapter[] {
  const paragraphs = script.split(/\n\s*\n/);
  const chapters: FoundChapter[] = [];
  let next = 0;
  for (const paragraph of paragraphs) {
    const text = paragraph.trim();
    if (next < headings.length && text === headings[next].trim()) {
      chapters.push({ title: text, words: 0 });
      next += 1;
    } else if (chapters.length > 0) {
      chapters[chapters.length - 1].words += countWords(text);
    }
  }
  return chapters;
}

/** A chapter of a project as the chapter list shows it. */
export interface ChapterRow {
  title: string;
  /** Its first sentence, to scroll to. */
  first: number;
  /** Seconds of rendered audio. */
  seconds: number;
  state: SentenceState;
}

/**
 * The project's chapters: each heading paragraph starts one and runs to the next. Text before
 * the first heading is not a chapter.
 */
export function chapterRows(
  sentences: Sentence[],
  chapters: string[],
  states: Record<number, SentenceState>,
): ChapterRow[] {
  const rows: ChapterRow[] = [];
  let members: Sentence[] = [];
  let next = 0;
  const close = () => {
    const row = rows[rows.length - 1];
    if (!row) return;
    row.seconds = members.reduce((total, { durationMs }) => total + durationMs, 0) / 1000;
    row.state = worstState(members.map(({ id }) => states[id] ?? "current"));
  };
  for (const sentence of sentences) {
    if (next < chapters.length && sentence.paragraph && sentence.text.trim() === chapters[next].trim()) {
      close();
      rows.push({ title: sentence.text.trim(), first: sentence.id, seconds: 0, state: "current" });
      members = [];
      next += 1;
    }
    if (rows.length > 0) members.push(sentence);
  }
  close();
  return rows;
}

/** The chapter playing at a position, from the spans of the Current render. */
export function chapterAt(rows: ChapterRow[], spans: { id: number; startMs: number }[], ms: number): ChapterRow | null {
  let found: ChapterRow | null = null;
  for (const row of rows) {
    const start = spans.find(({ id }) => id === row.first)?.startMs;
    if (start !== undefined && start <= ms) found = row;
  }
  return found;
}

/** Headings that start a chapter with words in it; a book's title above the first chapter is not one. */
export function chapterHeadings(script: string, headings: string[]): string[] {
  const empty = new Set(foundChapters(script, headings).filter(({ words }) => words === 0).map(({ title }) => title));
  return headings.filter((heading) => !empty.has(heading.trim()));
}
