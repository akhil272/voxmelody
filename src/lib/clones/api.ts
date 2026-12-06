import { invoke } from "@tauri-apps/api/core";
import { toAudioUrl } from "#lib/utils.js";
import type { CloneConsent, ClonedVoice, DesignVersion, Sample } from "./types.js";

export function listClones() {
  return invoke<ClonedVoice[]>("list_clones");
}

export function checkSample(samples: Float32Array<ArrayBuffer>) {
  return invoke<Sample>("check_sample", samples.buffer);
}

export function discardSample() {
  return invoke<void>("discard_sample");
}

/** A playable address for the checked recording or its cleaned copy. Revoke it after use. */
export async function loadSample(cleaned = false) {
  return toAudioUrl(await invoke<ArrayBuffer>("read_sample", { cleaned }));
}

/** Takes noise and room echo out of the checked recording; the original is kept. */
export function cleanSample() {
  return invoke<Sample>("clean_sample");
}

export function createClone(name: string, consent: CloneConsent, cleaned: boolean) {
  return invoke<ClonedVoice>("create_clone", { name, consent, cleaned });
}

/** Speaks the line in a new version of the described voice. */
export function designVoice(index: number, description: string, line: string) {
  return invoke<DesignVersion>("design_voice", { index, description, line });
}

/** A playable address for a version. Revoke it after use. */
export async function loadDesign(index: number) {
  return toAudioUrl(await invoke<ArrayBuffer>("read_design", { index }));
}

export function saveDesign(index: number, name: string, description: string) {
  return invoke<ClonedVoice>("save_design", { index, name, description });
}

export function discardDesign() {
  return invoke<void>("discard_design");
}

/** A playable address. Revoke it after use. */
export async function loadClone(id: string) {
  return toAudioUrl(await invoke<ArrayBuffer>("read_clone", { id }));
}

export function renameClone(id: string, name: string) {
  return invoke<void>("rename_clone", { id, name });
}

export function deleteClone(id: string) {
  return invoke<void>("delete_clone", { id });
}
