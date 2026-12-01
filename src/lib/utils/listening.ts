import type { Sentence, WordTime } from "#lib/projects/types.js";

/** Sentences the listening check flagged, in script order, with their place among all sentences from 1. */
export function flaggedSentences(sentences: Sentence[]): { sentence: Sentence; number: number }[] {
  return sentences.flatMap((sentence, index) => (sentence.flag ? [{ sentence, number: index + 1 }] : []));
}

/** Each flagged sentence's id, for the gutter. */
export function sentenceFlags(sentences: Sentence[]): number[] {
  return sentences.filter(({ flag }) => flag).map(({ id }) => id);
}

/**
 * The word of the sentence a flag points to, as written, for Pronunciation: the first script word
 * the check did not hear. Null when only audio was flagged, or nothing was left out or changed.
 */
export function flaggedWord(sentence: Sentence): string | null {
  const wanted = sentence.flag?.differences.find(({ script }) => script)?.script.split(" ")[0];
  if (!wanted) return null;
  const plain = (word: string) => word.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
  return sentence.text.split(/\s+/).find((word) => plain(word) === wanted)?.replace(/^[^\p{L}\p{N}]+|[^\p{L}\p{N}]+$/gu, "") ?? null;
}

/** The word said at `ms` into a take, if any. */
export function wordAt(words: WordTime[], ms: number): WordTime | null {
  return words.find(({ startMs, endMs }) => ms >= startMs && ms < endMs) ?? null;
}

/** The word whose text covers a place in the sentence, in UTF-16 units from its start. */
export function wordAtOffset(words: WordTime[], offset: number): WordTime | null {
  return words.find(({ from, to }) => offset >= from && offset <= to) ?? null;
}

/** Sentences rendered so far that make a long render, for the one-time offer of the check. */
export const LONG_RENDER_SENTENCES = 20;

/** A project long enough, and rendered, to offer the listening check once. */
export function offersListening(sentences: Sentence[], rendering: boolean): boolean {
  return !rendering && sentences.filter(({ take, outOfDate }) => take && !outOfDate).length >= LONG_RENDER_SENTENCES;
}
