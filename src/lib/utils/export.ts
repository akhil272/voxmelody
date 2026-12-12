import { EXPORT_DEFAULTS } from "#lib/constants.js";
import type { ExportChoices, ExportError, Project, Sentence } from "#lib/projects/types.js";

const EXPORT_ERRORS: readonly string[] = ["empty", "outOfDate", "missing", "diskFull", "output", "request"];

export function toExportError(error: unknown): ExportError {
  return typeof error === "string" && EXPORT_ERRORS.includes(error) ? (error as ExportError) : "output";
}

/** The project's last export choices, or the defaults. */
export function exportChoices(project: Project | null): ExportChoices {
  return { ...EXPORT_DEFAULTS, ...(project?.export ?? {}) };
}

/** Where each chapter starts: the first paragraph after the last chapter whose text is its heading. */
function chapterStarts(project: Project): number[] {
  const starts: number[] = [];
  let from = 0;
  for (const heading of project.chapters) {
    const offset = project.sentences
      .slice(from)
      .findIndex((sentence) => sentence.paragraph && sentence.text.trim() === heading.trim());
    if (offset < 0) continue;
    starts.push(from + offset);
    from += offset + 1;
  }
  return starts;
}

/** The sentences an export covers. */
export function exportSentences(project: Project, choices: ExportChoices, selected: number[]): Sentence[] {
  const { sentences } = project;
  if (choices.range === "selection") return sentences.filter(({ id }) => selected.includes(id));
  if (choices.range === "chapter") {
    const starts = chapterStarts(project);
    const start = starts[choices.chapter];
    if (start === undefined) return [];
    return sentences.slice(start, starts[choices.chapter + 1] ?? sentences.length);
  }
  return sentences;
}

/** How many of an export's sentences have audio that does not match the script. */
export function staleSentences(sentences: Sentence[]): number {
  return sentences.filter(({ outOfDate, failed }) => outOfDate || failed).length;
}
