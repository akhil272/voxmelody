import { invoke } from "@tauri-apps/api/core";
import type { MixRequest, PreviewTake } from "./types.js";

/** Queues a mix and returns its job. */
export function createMix(request: MixRequest) {
  return invoke<number>("create_mix", { request });
}

/** Mixes straight away for listening; nothing is added to the library. */
export function previewMix(request: MixRequest) {
  return invoke<PreviewTake>("preview_mix", { request });
}

/** Frees what the preview keeps while Mix is open. */
export function endMixPreview() {
  return invoke<void>("end_mix_preview");
}
