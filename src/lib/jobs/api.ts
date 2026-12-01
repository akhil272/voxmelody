import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Job } from "./types.js";

/** Seconds a request should take, once its model has run on this computer. */
export function estimateRender(submission: "speech" | "music", request: object) {
  return invoke<number | null>("estimate_render", { submission, request });
}

export function listJobs() {
  return invoke<Job[]>("list_jobs");
}

export function cancelJob(id: number) {
  return invoke<void>("cancel_job", { id });
}

export function retryJob(id: number) {
  return invoke<number>("retry_job", { id });
}

export function resumeJobs() {
  return invoke<void>("resume_jobs");
}

/** Holds the queue: the running job finishes and the rest wait. */
export function pauseQueue(paused: boolean) {
  return invoke<void>("pause_queue", { paused });
}

export function queuePaused() {
  return invoke<boolean>("queue_paused");
}

/** Moves a waiting job to just before another, or to the end. */
export function moveJob(id: number, before: number | null) {
  return invoke<boolean>("move_job", { id, before });
}

export function discardJobs() {
  return invoke<void>("discard_jobs");
}

export function onJobChanged(handler: (job: Job) => void) {
  return listen<Job>("jobs://changed", (event) => handler(event.payload));
}
