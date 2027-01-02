import type { Take } from "#lib/takes/types.js";

export type JobKind = "preview" | "voice" | "music" | "song" | "mix" | "transcript";
export type JobLane = "processor" | "graphics";
export type JobState = "waiting" | "running" | "finished" | "failed" | "cancelled" | "stopped";

export interface Job {
  id: number;
  kind: JobKind;
  lane: JobLane;
  title: string;
  state: JobState;
  progress: number;
  /** A stable error code when the job failed. */
  error: string | null;
  result: Take | null;
  createdMs: number;
  finishedMs: number | null;
}
