import type { ModelKind } from "#lib/models/types.js";

export type RecordingKind = Exclude<ModelKind, "transcribe"> | "song" | "mix";
export type LibraryError = "missing" | "mismatch" | "diskFull" | "storage";

export interface Recording {
  id: number;
  kind: RecordingKind;
  title: string;
  durationMs: number;
  peaks: number[];
  createdMs: number;
  /** True when it contains a cloned voice. */
  cloned: boolean;
  /** True when it contains a voice designed from a description. */
  designed?: boolean;
  available: boolean;
  /** The model that made it; absent for mixes and older recordings. */
  model?: string;
  /** The voice project whose Current render this is. */
  project?: string;
  /** The file's size on disk. */
  bytes: number;
}

export type LibraryFilter = "all" | "voice" | "music" | "mix";

export type LibrarySort = "newest" | "oldest" | "title" | "longest" | "largest";

/** The music session take a recording is. */
export interface FiledTake {
  session: string;
  number: number;
}

export interface SaveFolder {
  path: string;
  isDefault: boolean;
  /** False when the chosen folder cannot be reached. */
  available: boolean;
}
