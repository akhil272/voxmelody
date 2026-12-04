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

/** Headings that start a chapter with words in it; a book's title above the first chapter is not one. */
export function chapterHeadings(script: string, headings: string[]): string[] {
  const empty = new Set(foundChapters(script, headings).filter(({ words }) => words === 0).map(({ title }) => title));
  return headings.filter((heading) => !empty.has(heading.trim()));
}
