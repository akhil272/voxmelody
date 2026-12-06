import type { DeliveryOptions } from "#lib/models/types.js";

/** The voice a project speaks in. Pause only spaces the joined render. */
export interface ProjectVoice {
  model: string;
  voice: string;
  speed: number;
  pause: number;
  steps: number;
  /** How a take was said, for expressive voices; the project itself has none. */
  delivery?: Delivery;
}

export interface ProjectSummary {
  id: string;
  title: string;
  updatedMs: number;
  characters: number;
  sentenceCount: number;
  /** Sentences whose audio does not match their text and voice. */
  outOfDate: number;
  /** The Current render is missing or older than the sentences. */
  renderOutOfDate: boolean;
  libraryId: number | null;
  durationMs: number;
  /** Quick Voice keeps a plain script; Studio has chapters, speakers and takes. */
  mode: ProjectMode;
  chapterCount: number;
}

export type ProjectMode = "quick" | "studio";

export interface Project extends ProjectSummary {
  script: string;
  voice: ProjectVoice;
  named: boolean;
  sentences: Sentence[];
  spans: Span[];
  /** Chapter headings found in the script, in order. */
  chapters: string[];
  /** The choices of the last export. */
  export: ExportChoices | null;
  /** Named voices for dialogue; empty for a single voice. */
  speakers: Speaker[];
  /** The offer to set up speakers was answered. */
  dialogueDismissed: boolean;
  /** Speakers' lines are spoken together as a conversation. */
  natural: boolean;
}

export interface Speaker {
  id: number;
  name: string;
  model: string;
  voice: string;
  /** Absent uses the project's speed. */
  speed?: number;
  /** Index of a speaker colour token. */
  colour: number;
}

/** A change to one speaker; absent fields stay, a null speed returns to the project's. */
export interface SpeakerChange {
  name?: string;
  model?: string;
  voice?: string;
  speed?: number | null;
}

/** A conversation found in a script: its speakers by name, and who says each paragraph. */
export interface Dialogue {
  names: string[];
  /** The script without the labels. */
  script: string;
  /** For each paragraph, its speaker's place in `names`. */
  paragraphs: number[];
}

export type ExportFormat = "wav" | "mp3" | "flac" | "m4b";
export type CaptionFormat = "srt" | "vtt";
export type ExportLoudness = "standard" | "video" | "audiobook";
export type ExportRange = "whole" | "selection" | "chapter";

/** What the export dialog asks; the project remembers the last choices. */
export interface ExportChoices {
  format: ExportFormat;
  /** null leaves captions out. */
  captions: CaptionFormat | null;
  loudness: ExportLoudness;
  /** MP3 only, in kbps. */
  bitrate: number;
  range: ExportRange;
  chapter: number;
  perChapter: boolean;
  /** One file per speaker, the length of the whole. */
  perSpeaker: boolean;
  /** Captions as short phrases timed to their words, where the listening check has heard them. */
  phrases: boolean;
  /** Prepared for audiobook platforms by Fix: 44.1 kHz with room tone. */
  roomTone: boolean;
}

/** What keeps an export from suiting audiobook platforms. */
export type AudiobookIssue = "format" | "bitrate" | "loudness" | "roomTone";

export type ExportError = "empty" | "outOfDate" | "missing" | "diskFull" | "output" | "request";

/** What keeps Generate from running, or what it will do. */
export type ProjectStatus = "generate" | "update" | "upToDate";

export interface OwnVoice {
  model: string;
  voice: string;
}

/** A sentence's own settings, which win over the project's. */
export interface Own {
  voice?: OwnVoice;
  speed?: number;
  /** Seconds added after it; below zero shortens the pause. */
  pauseAfter?: number;
  /** The settings it keeps whatever the project's become. */
  locked?: ProjectVoice;
  /** How it is said, for expressive voices. */
  delivery?: Delivery;
}

/** How a sentence is said, for expressive voices. */
export interface Delivery {
  choice: string;
  /** From subtle (0.2) to strong (1), for models with a strength. */
  intensity?: number;
  /** A written instruction in place of the choice, for models that read one. */
  instruction?: string;
}

/** A change to some sentences; `null` clears a setting, a missing field keeps it. */
export interface OwnChange {
  voice?: OwnVoice | null;
  speed?: number | null;
  pauseAfter?: number | null;
  lock?: boolean;
  /** `null` returns to the natural reading. */
  delivery?: Delivery | null;
  reset?: boolean;
}

export interface Sentence {
  id: number;
  text: string;
  paragraph: boolean;
  outOfDate: boolean;
  failed: boolean;
  /** Its take's key, to play it on its own. */
  take: string | null;
  durationMs: number;
  peaks: number[];
  own: Own;
  /** How many takes it has to choose from. */
  takeCount: number;
  /** Its voice reads differently each time, so New take is offered. */
  newTake: boolean;
  /** Who says it, once the project has speakers. */
  speaker: number | null;
  /** How its voice can say it, for expressive voices; null otherwise. */
  delivery: DeliveryOptions | null;
  /** Its voice's pace can be set. */
  speed: boolean;
  /** What the listening check found that may not match the script; null when it sounds right or is marked OK. */
  flag: SentenceFlag | null;
  /** When each word is said in its take, once heard; empty otherwise. */
  words: WordTime[];
}

/** Where a take did not say what the script says, in normalised words. */
export interface Difference {
  script: string;
  heard: string;
}

export interface SentenceFlag {
  heard: string;
  differences: Difference[];
  clipped: boolean;
  longSilence: boolean;
}

/** A word of a sentence: its place in the text and when its take says it. */
export interface WordTime {
  from: number;
  to: number;
  startMs: number;
  endMs: number;
}

/** One of a sentence's takes. */
export interface TakeView {
  key: string;
  /** Counted from the oldest, from 1. */
  number: number;
  durationMs: number;
  createdMs: number;
  inUse: boolean;
  keep: boolean;
  silent: boolean;
  /** What it says; differs from the sentence when the text was edited since. */
  text: string;
  /** How it was spoken; null for takes made before this was recorded. */
  settings: ProjectVoice | null;
  /** Made by New take or Try 3, not by a change. */
  retake: boolean;
  /** For a take from a conversation, the first and last line spoken with it, from 1. */
  lines?: [number, number];
}

/** What made a take differ from the sentence as it is now, to label it. */
export type TakeLabel =
  | { kind: "text" }
  | { kind: "voice"; model: string; voice: string }
  | { kind: "speed"; speed: number }
  | { kind: "delivery"; name: string }
  | { kind: "time"; createdMs: number };

/** What changed since the version before. */
export type VersionChange =
  | { kind: "first" }
  | { kind: "edited"; count: number }
  | { kind: "voice"; model: string; voice: string }
  | { kind: "speed"; speed: number }
  | { kind: "takes"; count: number }
  | { kind: "settings" }
  | { kind: "restored"; fromMs: number }
  | { kind: "exported"; format: string };

export interface VersionView {
  id: number;
  createdMs: number;
  change: VersionChange;
  exported: boolean;
  /** Every take it used is still there, so it can be played and restored. */
  available: boolean;
  /** Matches the project as it is now. */
  current: boolean;
}

/** A word said another way. */
export interface Rule {
  word: string;
  /** How it should be said, spelled for the voice. */
  say: string;
  matchCase: boolean;
}

/** Where a word applies. */
export type WordScope = "project" | "all";

export interface WordsView {
  project: Rule[];
  all: Rule[];
}

/** A take ready to play, and where the sentence sits in it. */
export interface TakeClip {
  url: string;
  startMs: number;
  endMs: number;
}

/** Where a sentence sits in the Current render. */
export interface Span {
  id: number;
  startMs: number;
  endMs: number;
}

/** What the gutter shows for a sentence. */
export type SentenceState = "current" | "outOfDate" | "rendering" | "failed";

/** A sentence's place in the script text. */
export interface SentenceRange {
  id: number;
  from: number;
  to: number;
}
