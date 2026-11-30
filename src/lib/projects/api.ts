import { invoke } from "@tauri-apps/api/core";
import type { Project, ProjectSummary, ProjectVoice } from "./types.js";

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

/** Queues whatever is out of date and returns the job. */
export function renderProject(id: string) {
  return invoke<number>("render_project", { id });
}
