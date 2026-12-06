import type { PROJECT_STARTS } from "#lib/constants.js";
export type VoiceError =
  | "licence"
  | "notInstalled"
  | "noSpeech"
  | "tooLong"
  | "model"
  | "output"
  | "reference"
  | "request"
  | "engine"
  | "cancelled";

export interface Voice {
  id: string;
  name: string;
  model: string;
  language: string;
  gender?: "female" | "male";
  /** A region code such as "us" or "ie". */
  accent?: string;
  /** Made in My Voices; speaks every language listed. */
  cloned?: boolean;
  /** Of those, made from a description. */
  designed?: boolean;
  languages?: string[];
}

/** A voice as the picker shows it, with the model that speaks it. */
export interface VoiceChoice {
  voice: Voice;
  /** Stays the same across sizes of a family, for favourites and recent voices. */
  key: string;
  modelName: string;
  cloned: boolean;
  /** Its model can say a sentence warmly, calmly and so on. */
  expressive: boolean;
}

/** One voice sample, rendered once and kept. */
export interface SampleKey {
  model: string;
  voice: string;
  speed: number;
  text: string;
}

export interface SpeechRequest {
  text: string;
  model: string;
  voice: string;
  speed: number;
  preview: boolean;
  pause: number;
  threads: number;
  steps: number;
  sample?: boolean;
}

/** How a new project starts: one voice, a conversation, or a book with chapters. */
export type ProjectStart = (typeof PROJECT_STARTS)[number];
