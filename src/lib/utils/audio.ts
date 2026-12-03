import { convertFileSrc } from "@tauri-apps/api/core";

export function toAudioUrl(data: ArrayBuffer) {
  return URL.createObjectURL(new Blob([data], { type: "audio/wav" }));
}

/**
 * A file the page streams from disk. `version` changes when the file is rewritten in place,
 * so the player never plays an earlier copy.
 */
export function toFileUrl(path: string, version: number | string) {
  return `${convertFileSrc(path)}?v=${encodeURIComponent(String(version))}`;
}

/** Frees an address made by `toAudioUrl`; file addresses hold nothing. */
export function releaseAudioUrl(url: string | null | undefined) {
  if (url?.startsWith("blob:")) URL.revokeObjectURL(url);
}
