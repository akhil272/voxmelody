import { COPY } from "#lib/constants.js";

const WORDS = /[\p{L}\p{N}]+(?:['’.-][\p{L}\p{N}]+)*/gu;
/** Seconds of speech per character at normal speed before a voice has spoken here (about 155 words a minute). */
const DEFAULT_RATE = 0.065;

export function countWords(text: string) {
  return text.match(WORDS)?.length ?? 0;
}

/** Seconds the script should last: the voice's measured rate, or a default before that. */
export function speakingSeconds(characters: number, rate: number | null, speed: number) {
  return (characters * (rate ?? DEFAULT_RATE)) / Math.max(speed, 0.1);
}

/**
 * Seconds a project should last: rendered sentences by their takes, the rest by the voice's rate.
 * Without sentences yet, the whole script by rate.
 */
export function projectSeconds(
  sentences: { text: string; outOfDate: boolean; take: string | null; durationMs: number }[],
  characters: number,
  rate: number | null,
  speed: number,
) {
  if (sentences.length === 0) return speakingSeconds(characters, rate, speed);
  return sentences.reduce(
    (total, sentence) =>
      total +
      (sentence.take && !sentence.outOfDate
        ? sentence.durationMs / 1000
        : speakingSeconds(sentence.text.length, rate, speed)),
    0,
  );
}

/** "1,240 words · about 8 min". */
export function formatSpokenLength(words: number, seconds: number) {
  const { length } = COPY.voice;
  const minutes = Math.round(seconds / 60);
  const time =
    seconds < 60
      ? length.seconds(Math.max(1, Math.round(seconds / 5) * 5))
      : minutes < 60
        ? length.minutes(minutes)
        : length.hours(Math.floor(minutes / 60), minutes % 60);
  return length.line(words, time);
}
