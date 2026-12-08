import type { Take } from "#lib/takes/types.js";

export type MixError = "missing" | "audio" | "diskFull" | "output" | "request";

/** How much the music rises in pauses. */
export type Lift = "subtle" | "balanced" | "strong";

export interface MixRequest {
  voice: number;
  music: number;
  /** From 0 to 1. */
  volume: number;
  intro: number;
  outro: number;
  /** Lowers the music while the voice speaks. */
  duck: boolean;
  lift: Lift;
  /** Repeats short music to the end. */
  fit: boolean;
}

/** A preview mix in a file the page streams. */
export interface PreviewTake extends Take {
  path: string;
}
