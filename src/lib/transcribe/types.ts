export type TranscribeError =
  | "notInstalled"
  | "language"
  | "model"
  | "request"
  | "engine"
  | "cancelled"
  | "noSpeech"
  | "source"
  | "format"
  | "noAudio"
  | "missing"
  | "storage"
  | "microphone";

/** How a transcript is made. */
export interface TranscribeSettings {
  /** A model, or a family whose language packs are chosen by the language. */
  model: string;
  /** Empty when the language is detected. */
  language: string;
  /** Names and rare words to listen for. */
  vocabulary: string[];
  /** Zero keeps the model's own choice. */
  beam: number;
  cpuOnly: boolean;
}

export interface Transcript {
  id: string;
  title: string;
  source: "file" | "microphone";
  createdMs: number;
  updatedMs: number;
  /** Zero until the sound was read. */
  durationMs: number;
  peaks: number[];
  settings: TranscribeSettings;
  /** The language it was written in. */
  language: string;
  /** The model that wrote it. */
  model: string;
  /** The job that is writing it, or did last. */
  job: number | null;
  error: TranscribeError | null;
  /** The lines were changed by hand. */
  edited: boolean;
  /** How it begins. */
  excerpt: string;
  words: number;
}

export interface TranscriptLine {
  id: number;
  startMs: number;
  endMs: number;
  text: string;
  /** Starts a paragraph. */
  paragraph: boolean;
}

export interface OpenTranscript extends Transcript {
  lines: TranscriptLine[];
}

export type LineEdit =
  | { kind: "text"; line: number; text: string }
  | { kind: "split"; line: number; before: string; after: string }
  | { kind: "merge"; line: number };

export type TranscriptFormat = "txt" | "srt" | "vtt" | "json";
export type SubtitleStyle = "standard" | "short";

export interface TranscriptExport {
  format: TranscriptFormat;
  style: SubtitleStyle;
  /** Times in a text file. */
  times: boolean;
}

/** Text as a job writes it. */
export interface WrittenText {
  id: string;
  text: string;
  /** The text so far is replaced. */
  restart: boolean;
}

/** What was just heard; `partial` may still change and replaces the one before. */
export interface HeardText extends WrittenText {
  partial: string;
}

export type RecordingState = "off" | "starting" | "on" | "paused" | "finishing";

/** Where the caret goes next. */
export interface Caret {
  line: number;
  offset: number;
}
