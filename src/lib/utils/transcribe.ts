import { COPY, DETECT_LANGUAGE, MAX_TERM_LENGTH, MAX_TERMS } from "#lib/constants.js";
import type { ModelInfo } from "#lib/models/types.js";
import type { TranscribeError, Transcript, TranscriptFormat, TranscriptLine } from "#lib/transcribe/types.js";
import type { BrowseItem } from "./browse.js";
import { familyKey } from "./families.js";
import { formatDate, formatTime } from "./time.js";
import { languageLabel, languageNames } from "./voices.js";

export function toTranscribeError(error: unknown): TranscribeError {
  const code = error instanceof Error ? error.message : error;
  return typeof code === "string" && code in COPY.transcribe.errors ? (code as TranscribeError) : "engine";
}

/** Its name, or how it begins when it has none yet. */
export function transcriptName({ title, excerpt }: Transcript) {
  return title || excerpt || COPY.transcribe.untitled;
}

/** Adds or replaces a transcript, the most recently changed first. */
export function addTranscript(list: Transcript[], transcript: Transcript) {
  const others = list.filter(({ id }) => id !== transcript.id);
  return [transcript, ...others].sort((a, b) => b.updatedMs - a.updatedMs);
}

/** The pack of a model that knows a language. */
export function packFor(packs: ModelInfo[], language: string) {
  return language ? packs.find(({ languages }) => languages.includes(language)) : undefined;
}

/** The other languages that come with one, by name. */
export function languagesBeside(pack: ModelInfo, language: string) {
  const [own] = languageNames([language]);
  return languageNames(pack.languages).filter((name) => name !== own);
}

/** This computer's language among those the packs know, otherwise their first. */
export function suggestedLanguage(packs: ModelInfo[]) {
  const languages = packs.flatMap((pack) => pack.languages);
  const [system] = navigator.language.split("-");
  return languages.find((code) => code.split("-")[0] === system) ?? languages[0] ?? "";
}

/** Every language of the packs once, by name; `mark` changes the name of one whose pack is installed. */
export function packLanguages(packs: ModelInfo[], isInstalled: (id: string) => boolean, mark: (name: string) => string) {
  const options = packs.flatMap(({ id, languages }) =>
    languages.map((value) => ({ value, name: languageLabel(value), ready: isInstalled(id) })),
  );
  options.sort((a, b) => a.name.localeCompare(b.name));
  return options.map(({ value, name, ready }) => ({ value, label: ready ? mark(name) : name }));
}

/** Every language a model can write, those ready to use first. */
export function spokenLanguages(packs: ModelInfo[], isInstalled: (id: string) => boolean) {
  const { detect, needsDownload } = COPY.transcribe.languages;
  const options = packs.flatMap((pack) => {
    const ready = isInstalled(pack.id);
    return pack.languages.map((value) => ({ value, ready, name: languageLabel(value) }));
  });
  options.sort((a, b) => Number(b.ready) - Number(a.ready) || a.name.localeCompare(b.name));
  return [
    { value: DETECT_LANGUAGE, label: detect },
    ...options.map(({ value, ready, name }) => ({ value, label: ready ? name : needsDownload(name) })),
  ];
}

/** The line being said at a time, in milliseconds; null before the first. */
export function lineAt(lines: TranscriptLine[], ms: number) {
  let [low, high] = [0, lines.length];
  while (low < high) {
    const middle = (low + high) >> 1;
    if (lines[middle].startMs <= ms) low = middle + 1;
    else high = middle;
  }
  return lines[low - 1]?.id ?? null;
}

/** Words to listen for, written with commas or on lines of their own. */
export function parseTerms(text: string) {
  const terms = text.split(/[,\n]/).map((term) => term.trim());
  return [...new Set(terms)].filter((term) => term && term.length <= MAX_TERM_LENGTH).slice(0, MAX_TERMS);
}

export function isSubtitle(format: TranscriptFormat) {
  return format === "srt" || format === "vtt";
}

/** Both are the same model, or packs of one family. */
export function isSameModel(one: ModelInfo | undefined, other: ModelInfo | undefined) {
  return !!one && !!other && familyKey(one) === familyKey(other);
}

/** A transcript in a list: its name, length and when it changed. */
export function transcriptItem(transcript: Transcript): BrowseItem {
  const detail = COPY.transcribe.details(formatTime(transcript.durationMs / 1000), formatDate(transcript.updatedMs));
  return { id: transcript.id, title: transcriptName(transcript), updatedMs: transcript.updatedMs, detail };
}
