import type { Job } from "#lib/jobs/types.js";

const ACTIVE = new Set(["waiting", "running"]);

export function isActiveJob(job: Job) {
  return ACTIVE.has(job.state);
}

/** True once a job can no longer change. */
export function isDoneJob(job: Job) {
  return !isActiveJob(job) && job.state !== "stopped";
}

/** Adds or replaces a job, keeping the list in the order jobs were made. */
export function mergeJob(jobs: Job[], job: Job) {
  const others = jobs.filter(({ id }) => id !== job.id);
  return [...others, job].sort((a, b) => a.id - b.id);
}

/** Average progress of the running jobs, from 0 to 1. */
export function jobsProgress(jobs: Job[]) {
  const running = jobs.filter(({ state }) => state === "running");
  if (running.length === 0) return 0;
  return running.reduce((total, { progress }) => total + progress, 0) / running.length;
}

/**
 * The job that `id` should go just before to land at `to` among `ids` (its own place removed
 * first), or null for the end.
 */
export function moveBefore(ids: number[], id: number, to: number): number | null {
  const rest = ids.filter((other) => other !== id);
  return rest[Math.max(0, to)] ?? null;
}

/**
 * The jobs worth keeping on the page: everything unfinished, and the newest `history` finished
 * renders. A finished preview has been heard and is dropped, so a long editing session never piles up.
 */
export function trimJobs(jobs: Job[], history: number) {
  const done = jobs.filter((job) => isDoneJob(job) && job.kind !== "preview");
  const kept = new Set(done.slice(-history).map(({ id }) => id));
  return jobs.filter((job) => !isDoneJob(job) || kept.has(job.id));
}
