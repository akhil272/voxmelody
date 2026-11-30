import { invoke } from "@tauri-apps/api/core";
import type { SpeechRequest, Voice } from "./types.js";

export function listVoices() {
  return invoke<Voice[]>("list_voices");
}

/** Queues speech and returns its job. */
export function speak(request: SpeechRequest) {
  return invoke<number>("speak", { request });
}
