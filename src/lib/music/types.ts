import type { Recording } from "#lib/library/types.js";

export type MusicError =
  | "notInstalled"
  | "model"
  | "output"
  | "request"
  | "engine"
  | "cancelled"
  | "missing"
  | "storage";
export type MusicMode = "instrumental" | "song";
export type SongSection = "intro" | "verse" | "chorus" | "bridge" | "outro";
export type Processor = "auto" | "cpu";
/** How a model likes to be described. */
export type MusicGuide = "aceStep" | "magenta" | "heartmula";
/** Why Generate waits, shown beside it. */
export type MusicReason = "describe" | "lyrics" | "promptLength" | "lyricsLength" | "tempo" | "seed" | "full";

/** Null or zero keeps the model's own choice. */
export interface MusicOptions {
  seed: number | null;
  steps: number;
  guidance: number;
  creativity: number;
  cpuOnly: boolean;
}

export interface MusicRequest {
  model: string;
  prompt: string;
  seconds: number;
  bpm: number;
  key: string;
  song: { lyrics: string; language: string } | null;
  options: MusicOptions;
  /** The session the take belongs to. */
  session?: string;
}

/** What the composer holds; saved with the session as the person writes. */
export interface MusicDraft {
  mode: MusicMode;
  model: string;
  prompt: string;
  lyrics: string;
  language: string;
  /** A length in seconds as text, or Custom. */
  length: string;
  seconds: number;
  /** Fit to lyrics, a length in seconds as text, or Custom. */
  songLength: string;
  songSeconds: number;
  /** Empty lets the model choose. */
  bpm: string;
  key: string;
  seed: string;
  /** Steps chosen per model, since models need very different numbers. */
  steps: Record<string, number>;
  guidance: number;
  creativity: number;
  processor: Processor;
}

export interface MusicTake {
  /** Stays with the take while the session lives. */
  number: number;
  kept: boolean;
  createdMs: number;
  /** The request that made it. */
  recipe: MusicRequest;
  recording: Recording;
}

export interface MusicSession {
  /** Also chooses the session's artwork. */
  id: string;
  /** Empty until named. */
  name: string;
  named: boolean;
  createdMs: number;
  updatedMs: number;
  draft: Partial<MusicDraft> | null;
  /** Newest first. */
  takes: MusicTake[];
  nextTake: number;
  maxTakes: number;
}

export interface MusicSessionSummary {
  id: string;
  name: string;
  updatedMs: number;
  takes: number;
  current: boolean;
  /** Its takes' Library recordings. */
  recordings: { recording: number; number: number }[];
}

export interface MusicExample {
  label: string;
  prompt: string;
  bpm?: number;
  lyrics?: string;
}
