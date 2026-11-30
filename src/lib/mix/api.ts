import { invoke } from "@tauri-apps/api/core";
import type { MixRequest } from "./types.js";

/** Queues a mix and returns its job. */
export function createMix(request: MixRequest) {
  return invoke<number>("create_mix", { request });
}
