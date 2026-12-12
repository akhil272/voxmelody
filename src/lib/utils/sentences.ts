import type { Sentence, SentenceRange, SentenceState, Span } from "#lib/projects/types.js";

/**
 * Where each sentence sits in the script. Sentences are trimmed pieces of the script in order,
 * so each is found after the one before it.
 */
export function locateSentences(script: string, sentences: Pick<Sentence, "id" | "text">[]): SentenceRange[] {
  const ranges: SentenceRange[] = [];
  let cursor = 0;
  for (const { id, text } of sentences) {
    const from = script.indexOf(text, cursor);
    if (from < 0) continue;
    ranges.push({ id, from, to: from + text.length });
    cursor = from + text.length;
  }
  return ranges;
}

/** The sentence at a position, or the nearest one before it. */
export function sentenceAt(ranges: SentenceRange[], position: number): SentenceRange | undefined {
  let found: SentenceRange | undefined;
  for (const range of ranges) {
    if (range.from > position) break;
    found = range;
  }
  return found ?? ranges[0];
}

/** Sentences a selection touches. */
export function sentencesBetween(ranges: SentenceRange[], from: number, to: number) {
  return ranges.filter((range) => range.to > from && range.from < Math.max(to, from + 1)).map(({ id }) => id);
}

/** The sentence being spoken at a time in the Current render. */
export function spanAt(spans: Span[], ms: number): Span | undefined {
  return spans.find((span) => ms >= span.startMs && ms < span.endMs) ?? spans.findLast((span) => span.startMs <= ms);
}

export function sentenceState(sentence: Sentence, rendering: boolean): SentenceState {
  if (sentence.failed) return "failed";
  if (sentence.outOfDate) return rendering ? "rendering" : "outOfDate";
  return "current";
}

/** The state that matters most among several sentences, for a line in the gutter. */
export function worstState(states: SentenceState[]): SentenceState {
  const order: SentenceState[] = ["failed", "rendering", "outOfDate", "current"];
  return order.find((state) => states.includes(state)) ?? "current";
}

/** Sentences that keep their own voice or are locked, for the side panel. */
export function countOwnVoices(sentences: Sentence[]) {
  return sentences.filter(({ own }) => own.voice || own.locked).length;
}

/** The value every item shares, or null when they differ or there are none. */
export function commonOf<T>(values: T[]): { value: T } | null {
  if (values.length === 0) return null;
  const [first] = values;
  return values.every((value) => value === first) ? { value: first } : null;
}

/** A sentence's place in the project, counted from 1; 0 when it is not there. */
export function sentenceNumber(sentences: Pick<Sentence, "id">[], id: number) {
  return sentences.findIndex((sentence) => sentence.id === id) + 1;
}
