import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toFileName, toFileUrl } from "#lib/utils.js";
import type { Recording, SaveFolder } from "./types.js";

export function listRecordings() {
  return invoke<Recording[]>("list_recordings");
}

/** A playable address that streams the file from disk, however long it is. */
export async function loadRecording(id: number) {
  return toFileUrl(await invoke<string>("recording_source", { id }), Date.now());
}

export function renameRecording(id: number, title: string) {
  return invoke<void>("rename_recording", { id, title });
}

export function deleteRecordings(ids: number[]) {
  return invoke<void>("delete_recordings", { ids });
}

/** Resolves to false when the user closes the save dialog. */
export function exportRecording(id: number, title: string) {
  return invoke<boolean>("export_recording", { id, name: `${toFileName(title)}.wav` });
}

/** Copies several recordings to a folder. Resolves to false when the user closes the folder picker. */
export function exportRecordings(ids: number[]) {
  return invoke<boolean>("export_recordings", { ids });
}

/** Resolves to false when the user closes the file picker. */
export function relinkRecording(id: number) {
  return invoke<boolean>("relink_recording", { id });
}

export function readSaveFolder() {
  return invoke<SaveFolder>("save_folder");
}

/** Resolves to false when the user closes the folder picker. */
export function changeSaveFolder() {
  return invoke<boolean>("change_save_folder");
}

export function restoreSaveFolder() {
  return invoke<void>("restore_save_folder");
}

export function onLibraryChanged(handler: () => void) {
  return listen("library://changed", handler);
}
