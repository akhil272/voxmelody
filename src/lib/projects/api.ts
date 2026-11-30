import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { toAudioUrl } from "#lib/utils.js";
import type { OwnChange, Project, ProjectSummary, ProjectVoice } from "./types.js";

/** The given project, or the last one; null when there is none. */
export function openProject(id: string | null) {
  return invoke<Project | null>("open_project", { id });
}

/** Saves the script and voice; null when an unsaved project is still empty. */
export function saveProject(id: string | null, script: string, voice: ProjectVoice) {
  return invoke<Project | null>("save_project", { request: { id, script, voice } });
}

export function newProject(previous: string | null) {
  return invoke<void>("new_project", { previous });
}

export function renameProject(id: string, title: string) {
  return invoke<Project>("rename_project", { id, title });
}

/** Newest first. */
export function listProjects() {
  return invoke<ProjectSummary[]>("list_projects");
}

/** Queues whatever is out of date and returns the job; `interactive` puts a few edited sentences first. */
export function renderProject(id: string, interactive: boolean) {
  return invoke<number>("render_project", { id, interactive });
}

/** A project as it is now. */
export function readProject(id: string) {
  return invoke<Project>("read_project", { id });
}

export function changeSentences(id: string, ids: number[], change: OwnChange) {
  return invoke<Project>("change_sentences", { id, ids, change });
}

/** Lets failed sentences render again; no ids means every one. */
export function retrySentences(id: string, ids: number[] = []) {
  return invoke<Project>("retry_sentences", { id, ids });
}

/** A playable address for one sentence's take. Revoke it after use. */
export async function loadSentence(id: string, key: string) {
  return toAudioUrl(await invoke<ArrayBuffer>("read_sentence_take", { id, key }));
}

/** Runs when a project's sentences or render change, with its id. */
export function onProjectChanged(handler: (id: string) => void) {
  return listen<string>("projects://changed", (event) => handler(event.payload));
}
