import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { Graphics, LocationStatus, ModelInfo, PackStatus, SystemInfo } from "./types.js";

export function listModels() {
  return invoke<ModelInfo[]>("list_models");
}

export function listPacks() {
  return invoke<PackStatus[]>("list_packs");
}

export function downloadPack(id: string) {
  return invoke<void>("download_pack", { id });
}

export function pausePack(id: string) {
  return invoke<void>("pause_pack", { id });
}

export function removePack(id: string) {
  return invoke<void>("remove_pack", { id });
}

export function getSystemInfo() {
  return invoke<SystemInfo>("system_info");
}

export function getGraphics() {
  return invoke<Graphics | null>("graphics_info");
}

export function getLocation() {
  return invoke<LocationStatus>("models_location");
}

export function changeLocation() {
  return invoke<void>("change_models_location");
}

export function restoreLocation() {
  return invoke<void>("restore_models_location");
}

export function onLocation(handler: (status: LocationStatus) => void) {
  return listen<LocationStatus>("models://location", (event) => handler(event.payload));
}

export function onPackStatus(handler: (status: PackStatus) => void) {
  return listen<PackStatus>("models://status", (event) => handler(event.payload));
}

/** Models whose licence conditions were accepted in their current version. */
export function acceptedLicences() {
  return invoke<string[]>("accepted_licences");
}

/** Records that the licence conditions of a model were accepted in the version shown. */
export function acceptLicence(id: string, version: string) {
  return invoke<void>("accept_licence", { id, version });
}
