import { invoke } from "@tauri-apps/api/core";
import type { MusicRequest } from "./types.js";

/** Queues a track and returns its job. */
export function compose(request: MusicRequest) {
  return invoke<number>("compose", { request });
}
