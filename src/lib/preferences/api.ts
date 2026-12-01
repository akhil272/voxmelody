import { invoke } from "@tauri-apps/api/core";
import type { Preferences } from "./types.js";

export function readPreferences() {
  return invoke<Preferences>("read_preferences");
}

/** True while the computer runs on its battery. */
export function onBattery() {
  return invoke<boolean>("on_battery");
}

export function savePreferences(preferences: Preferences) {
  return invoke<void>("save_preferences", { preferences });
}
