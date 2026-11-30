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

export function discardJobs() {
  return invoke<void>("discard_jobs");
}

export function onJobChanged(handler: (job: Job) => void) {
  return listen<Job>("jobs://changed", (event) => handler(event.payload));
}
