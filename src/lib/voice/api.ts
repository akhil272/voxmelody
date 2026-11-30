import { invoke } from "@tauri-apps/api/core";
import { toAudioUrl } from "#lib/utils.js";
import type { SampleKey, SpeechRequest, Voice } from "./types.js";

export function listVoices() {
  return invoke<Voice[]>("list_voices");
}

/** Queues speech and returns its job. */
export function speak(request: SpeechRequest) {
  return invoke<number>("speak", { request });
}

/** A voice sample that was rendered before; rejects when there is none yet. */
export async function readSample(key: SampleKey) {
  return toAudioUrl(await invoke<ArrayBuffer>("read_voice_sample", { key }));
}
