/** The voice a project speaks in. Pause only spaces the joined render. */
export interface ProjectVoice {
  model: string;
  voice: string;
  speed: number;
  pause: number;
  steps: number;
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
}

export interface Project extends ProjectSummary {
  script: string;
  voice: ProjectVoice;
  named: boolean;
  sentences: Sentence[];
  spans: Span[];
}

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
}

/** A change to some sentences; `null` clears a setting, a missing field keeps it. */
export interface OwnChange {
  voice?: OwnVoice | null;
  speed?: number | null;
  pauseAfter?: number | null;
  lock?: boolean;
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
