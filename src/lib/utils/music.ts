import {
  AUTO_BPM,
  AUTO_KEY,
  AUTO_LANGUAGE,
  AUTO_LENGTH,
  BPM,
  COPY,
  CUSTOM_LENGTH,
  DEFAULT_CREATIVITY,
  DEFAULT_GUIDANCE,
  DEFAULT_GUIDE,
  DEFAULT_LENGTH,
  DEFAULT_SONG_LENGTH,
  FIT_LYRICS,
  INSTRUMENTAL_LENGTHS,
  MAX_SEED,
  MUSIC_GUIDES,
  MUSIC_KEYS,
  PROCESSORS,
  SONG_LANGUAGES,
  SONG_LENGTHS,
} from "#lib/constants.js";
import type { ModelInfo } from "#lib/models/types.js";
import type { MusicDraft, MusicGuide, MusicMode, MusicRequest, MusicTake } from "#lib/music/types.js";
import { formatBytes } from "./format.js";
import { formatTime } from "./time.js";

/** Take 03, padded so takes line up. */
export function takeName(number: number) {
  return COPY.music.deck.take(number);
}

/** The duration choices for a type of track. */
export function lengthOptions(mode: MusicMode) {
  const copy = COPY.music;
  const lengths = (mode === "song" ? SONG_LENGTHS : INSTRUMENTAL_LENGTHS).map((seconds) => ({
    value: String(seconds),
    label: formatTime(seconds),
  }));
  const fit = mode === "song" ? [{ value: FIT_LYRICS, label: copy.fitLyrics }] : [];
  return [...fit, ...lengths, { value: CUSTOM_LENGTH, label: copy.custom }];
}

/** How a model likes to be described. */
export function musicGuide(model: string | undefined): MusicGuide {
  return (model && MUSIC_GUIDES[model]) || DEFAULT_GUIDE;
}

export function defaultDraft(model = "", mode: MusicMode = "instrumental"): MusicDraft {
  return {
    mode,
    model,
    prompt: "",
    lyrics: "",
    language: AUTO_LANGUAGE,
    length: String(DEFAULT_LENGTH),
    seconds: DEFAULT_LENGTH,
    songLength: FIT_LYRICS,
    songSeconds: DEFAULT_SONG_LENGTH,
    bpm: "",
    key: AUTO_KEY,
    seed: "",
    steps: {},
    guidance: DEFAULT_GUIDANCE,
    creativity: DEFAULT_CREATIVITY,
    processor: "auto",
  };
}

/** A saved draft with anything missing or out of range put back to its default. */
export function toDraft(saved: Partial<MusicDraft> | null | undefined): MusicDraft {
  const draft = { ...defaultDraft(), ...(saved ?? {}) };
  const lengths = new Set(lengthOptions("instrumental").map((option) => option.value));
  const songLengths = new Set(lengthOptions("song").map((option) => option.value));
  if (draft.mode !== "song") draft.mode = "instrumental";
  if (!lengths.has(draft.length)) draft.length = String(DEFAULT_LENGTH);
  if (!songLengths.has(draft.songLength)) draft.songLength = FIT_LYRICS;
  if (!MUSIC_KEYS.some((key) => key.value === draft.key)) draft.key = AUTO_KEY;
  if (!SONG_LANGUAGES.some((language) => language.value === draft.language)) draft.language = AUTO_LANGUAGE;
  if (draft.processor !== "cpu") draft.processor = "auto";
  return draft;
}

/** The length choice that holds a number of seconds. */
function lengthChoice(seconds: number, lengths: number[]) {
  return lengths.includes(seconds) ? String(seconds) : CUSTOM_LENGTH;
}

/** The settings that made a take, ready to edit. */
export function recipeToDraft(recipe: MusicRequest, base: MusicDraft): MusicDraft {
  const song = !!recipe.song;
  const options = recipe.options;
  return {
    ...base,
    mode: song ? "song" : "instrumental",
    model: recipe.model,
    prompt: recipe.prompt,
    lyrics: recipe.song?.lyrics ?? base.lyrics,
    language: recipe.song?.language || AUTO_LANGUAGE,
    length: song ? base.length : lengthChoice(recipe.seconds, INSTRUMENTAL_LENGTHS),
    seconds: song ? base.seconds : recipe.seconds,
    songLength: !song ? base.songLength : recipe.seconds === AUTO_LENGTH ? FIT_LYRICS : lengthChoice(recipe.seconds, SONG_LENGTHS),
    songSeconds: song && recipe.seconds !== AUTO_LENGTH ? recipe.seconds : base.songSeconds,
    bpm: recipe.bpm === AUTO_BPM ? "" : String(recipe.bpm),
    key: recipe.key || AUTO_KEY,
    seed: options.seed === null ? "" : String(options.seed),
    steps: options.steps ? { ...base.steps, [recipe.model]: options.steps } : base.steps,
    guidance: options.guidance || base.guidance,
    creativity: options.creativity || base.creativity,
    processor: options.cpuOnly ? "cpu" : "auto",
  };
}

/** A tempo as typed: empty for Auto, otherwise a whole number in range, or null when invalid. */
export function parseTempo(text: string): number | null {
  const value = text.trim();
  if (!value) return AUTO_BPM;
  if (!/^\d+$/.test(value)) return null;
  const bpm = Number(value);
  return bpm >= BPM.min && bpm <= BPM.max ? bpm : null;
}

/** A seed for a take that was asked for a random one, so the take can be made again. */
export function randomSeed() {
  return crypto.getRandomValues(new Uint32Array(1))[0] % (MAX_SEED + 1);
}

/** The key as it reads in the key list. */
export function keyLabel(key: string) {
  return MUSIC_KEYS.find((option) => option.value === key)?.label ?? key;
}

/** A take's type, model, tempo and key, as short parts for one line. */
export function describeTake(take: MusicTake, model: ModelInfo | undefined) {
  const { recipe } = take;
  return [
    COPY.music.modes[recipe.song ? "song" : "instrumental"],
    model?.name ?? recipe.model,
    recipe.bpm ? COPY.music.bpm(recipe.bpm) : "",
    recipe.key ? keyLabel(recipe.key) : "",
  ].filter(Boolean);
}

/** A take's line in the takes list: model, length, tempo and key, then its size. */
export function takeLine(take: MusicTake, model: ModelInfo | undefined) {
  const [, name, ...rest] = describeTake(take, model);
  return [name, formatTime(take.recording.durationMs / 1000), ...rest, formatBytes(take.recording.bytes ?? 0)].join(" · ");
}

/** The settings that made a take, as label and value rows; `installed` says whether its model still is. */
export function takeSettings(take: MusicTake, model: ModelInfo | undefined, installed: boolean) {
  const copy = COPY.music.recipe;
  const { recipe } = take;
  const { options, song } = recipe;
  const length = formatTime(take.recording.durationMs / 1000);
  const rows: [string, string][] = [
    [copy.description, recipe.prompt],
    [copy.type, COPY.music.modes[song ? "song" : "instrumental"]],
    [copy.model, `${model?.name ?? recipe.model}${installed ? "" : ` · ${copy.removed}`}`],
    [copy.duration, song && recipe.seconds === AUTO_LENGTH ? `${length} · ${COPY.music.fitLyrics}` : length],
  ];
  if (model?.music?.tempo) {
    rows.push([copy.tempo, recipe.bpm ? COPY.music.bpm(recipe.bpm) : COPY.music.auto]);
    rows.push([copy.key, recipe.key ? keyLabel(recipe.key) : COPY.music.auto]);
  }
  if (song) {
    if (model?.music?.language) {
      const language = SONG_LANGUAGES.find((item) => item.value === song.language)?.label ?? COPY.music.auto;
      rows.push([copy.language, song.language ? language : COPY.music.auto]);
    }
    rows.push([copy.lyrics, song.lyrics]);
  }
  rows.push([copy.seed, options.seed === null ? COPY.music.random : String(options.seed)]);
  if (options.steps) rows.push([copy.steps, String(options.steps)]);
  if (options.creativity) rows.push([copy.creativity, options.creativity.toFixed(2)]);
  if (options.guidance) rows.push([copy.guidance, options.guidance.toFixed(1)]);
  rows.push([copy.processor, PROCESSORS.find((item) => item.value === (options.cpuOnly ? "cpu" : "auto"))?.label ?? ""]);
  rows.push([copy.size, formatBytes(take.recording.bytes ?? 0)]);
  return rows;
}

/** The controls a music model follows, in words. */
export function musicControls(model: ModelInfo) {
  const { controls } = COPY.music.modelInfo;
  const music = model.music;
  return [
    music?.tempo && controls.tempo,
    music?.song && music.language && controls.language,
    music?.creativity && controls.creativity,
    music?.guidance && controls.guidance,
  ].filter((control): control is (typeof controls)[keyof typeof controls] => !!control);
}

export function takesBytes(takes: MusicTake[]) {
  return takes.reduce((total, take) => total + (take.recording.bytes ?? 0), 0);
}

/**
 * Puts `token` between `start` and `end`, on its own when `separator` asks: a space for a
 * phrase in a description, a line break for a lyric section. Returns the text and the caret after it.
 */
export function insertText(value: string, start: number, end: number, token: string, separator: " " | "\n") {
  const before = value.slice(0, start);
  const after = value.slice(end);
  const lead = before && !before.endsWith(separator) && !(separator === " " && /\s$/.test(before)) ? separator : "";
  const tail = separator === "\n" ? (after.startsWith("\n") ? "" : "\n") : after && !/^[\s,.;]/.test(after) ? " " : "";
  const text = `${before}${lead}${token}${tail}${after}`;
  return { text, caret: before.length + lead.length + token.length + tail.length };
}
