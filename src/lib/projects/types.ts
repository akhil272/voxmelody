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
  sentences: number;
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
}

/** What keeps Generate from running, or what it will do. */
export type ProjectStatus = "generate" | "update" | "upToDate";
