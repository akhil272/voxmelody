import {
  ALL_LANGUAGES,
  COPY,
  LANGUAGE_LABELS,
  REVIEWED_LANGUAGES,
  SAMPLE_FALLBACK,
  VOICE_SAMPLES,
} from "#lib/constants.js";
import type { ModelInfo } from "#lib/models/types.js";
import type { ProjectStatus, ProjectSummary } from "#lib/projects/types.js";
import type { Voice, VoiceChoice } from "#lib/voice/types.js";
import { familyKey } from "./families.js";

function baseLanguage(language: string) {
  return language.split("-")[0];
}

/** The chosen voice, or the closest one another model has. */
export function closestVoice(voices: Voice[], choice: Voice | null): Voice | undefined {
  if (!choice) return voices[0];
  const speaking = voices.filter(({ language }) => language === choice.language);
  return (
    voices.find(({ id, model }) => id === choice.id && model === choice.model) ??
    speaking.find(({ name }) => name === choice.name) ??
    speaking[0] ??
    voices.find(({ language }) => baseLanguage(language) === baseLanguage(choice.language)) ??
    voices[0]
  );
}

const LANGUAGE_NAMES = new Intl.DisplayNames(["en"], { type: "language", languageDisplay: "standard" });

export function languageLabel(language: string) {
  return LANGUAGE_LABELS[language.toLowerCase()] ?? LANGUAGE_NAMES.of(language) ?? language;
}

/** Each language once, by name. */
export function toLanguageOptions(voices: Voice[]) {
  return [...new Set(voices.flatMap(({ language, languages }) => languages ?? [language]))]
    .map((language) => ({ value: language, label: languageLabel(language) }))
    .sort((a, b) => a.label.localeCompare(b.label));
}

/** Each language once by name, without its region: "English", not "English (UK)". */
export function languageNames(languages: string[]) {
  return [...new Set(languages.map((language) => languageLabel(language).replace(/ \(.*\)$/, "")))];
}

/** A few names, or a count when there are many. */
export function summariseLanguages(languages: string[]) {
  const names = languageNames(languages);
  return names.length === 0 ? "" : names.length === 1 ? names[0] : String(names.length);
}

/** The sentence a voice reads as its sample. */
export function sampleText(language: string) {
  return VOICE_SAMPLES[language] ?? VOICE_SAMPLES[baseLanguage(language)] ?? VOICE_SAMPLES[SAMPLE_FALLBACK];
}

/** Stays the same across the sizes of a family, such as Kitten Nano and Mini. */
export function voiceKey(model: ModelInfo, voice: Voice) {
  return `${familyKey(model)}/${voice.id}`;
}

/**
 * Gender, accent and model, such as "Female · UK · Kokoro"; `language` leads with the language
 * instead of the accent. The model tells apart voices of the same name.
 */
export function describeVoice({ voice, cloned, modelName }: VoiceChoice, language = false) {
  const { genders, accents, picker } = COPY.voice;
  const gender = voice.gender && genders[voice.gender];
  const accent = voice.accent && accents[voice.accent];
  const parts = cloned
    ? [languageLabel(voice.language), voice.designed ? picker.designed : picker.cloned]
    : language
      ? [languageLabel(voice.language), gender]
      : [gender, accent ?? (voice.accent ? undefined : languageLabel(voice.language))];
  return [...parts, modelName].filter(Boolean).join(" · ");
}

export interface VoiceFilter {
  search: string;
  /** A language, or `ALL_LANGUAGES`. */
  language: string;
  favourites: boolean;
  isFavourite: (key: string) => boolean;
}

export interface VoiceSection {
  id: "mine" | "recent" | "all" | "favourites";
  choices: VoiceChoice[];
}

function matches(choice: VoiceChoice, { search, favourites, isFavourite }: VoiceFilter) {
  // Every word must match, in any order, so "uk male" finds George.
  const text = `${choice.voice.name} ${describeVoice(choice)} ${describeVoice(choice, true)}`;
  // Words match from their start, so "male" never finds "Female".
  const known = text.toLowerCase().split(/[\s·()]+/);
  const words = search.toLowerCase().split(/\s+/).filter(Boolean);
  const found = words.every((word) => known.some((item) => item.startsWith(word)));
  return found && (!favourites || isFavourite(choice.key));
}

/** Native speakers have reviewed voices in this language, such as "en-gb" for English. */
export function isReviewed(language: string) {
  return REVIEWED_LANGUAGES.includes(language.split("-")[0].toLowerCase());
}

/** A voice speaks a language: a preset its own, a voice from My Voices each its model can. */
export function speaksLanguage(voice: Voice, language: string) {
  return language === ALL_LANGUAGES || (voice.languages ?? [voice.language]).includes(language);
}

/** A voice speaks a language in any of its regions or scripts: "pt-br" for "pt", "zh" for "zh-Hans". */
export function sharesLanguage(voice: Voice, language: string) {
  return (voice.languages ?? [voice.language]).some((code) => baseLanguage(code) === baseLanguage(language));
}

/**
 * The picker's sections: cloned voices, then recent ones, then the rest, each once.
 * A cloned voice is listed under each language it speaks.
 * A search that finds nothing in the chosen language finds it in the others.
 */
export function voiceSections(choices: VoiceChoice[], recent: string[], filter: VoiceFilter): VoiceSection[] {
  const shown = choices.filter((choice) => matches(choice, filter));
  const mine = shown.filter(({ cloned, voice }) => cloned && speaksLanguage(voice, filter.language));
  const builtIn = shown.filter(({ cloned }) => !cloned);
  const inLanguage = builtIn.filter(({ voice }) => filter.language === ALL_LANGUAGES || voice.language === filter.language);
  const query = filter.search.trim().toLowerCase();
  // A search with no match in the chosen language looks in every language, so "uk male" works from US English.
  const matching = inLanguage.length > 0 || !query ? inLanguage : builtIn;
  // A voice found by its name comes first, whatever its language.
  const named = query ? builtIn.filter(({ voice }) => voice.name.toLowerCase().startsWith(query)) : [];
  const speaking = [...named, ...matching.filter((choice) => !named.includes(choice))];
  if (filter.favourites) {
    return [{ id: "favourites" as const, choices: [...mine, ...speaking] }].filter(({ choices }) => choices.length);
  }
  const recents = recent.flatMap((key) => speaking.filter((choice) => choice.key === key));
  const rest = speaking.filter((choice) => !recents.includes(choice));
  const sections: VoiceSection[] = [
    { id: "mine", choices: mine },
    { id: "recent", choices: recents },
    { id: "all", choices: rest },
  ];
  return sections.filter(({ choices }) => choices.length > 0);
}

/** What Generate does for a project: everything, the changed sentences, or nothing. */
export function projectStatus(project: ProjectSummary | null): ProjectStatus {
  if (!project || project.libraryId === null) return "generate";
  return project.outOfDate > 0 || project.renderOutOfDate ? "update" : "upToDate";
}

