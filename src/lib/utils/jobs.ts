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
