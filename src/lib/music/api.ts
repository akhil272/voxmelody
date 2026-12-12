import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type { MusicDraft, MusicRequest, MusicSession, MusicSessionSummary } from "./types.js";

/** Queues a track and returns its job. */
export function compose(request: MusicRequest) {
  return invoke<number>("compose", { request });
}

export function listSessions() {
  return invoke<MusicSessionSummary[]>("list_music_sessions");
}

/** Opens a session, or the current one when none is given. */
export function openSession(id: string | null = null) {
  return invoke<MusicSession>("open_music_session", { id });
}

export function createSession(name: string, draft: MusicDraft) {
  return invoke<MusicSession>("create_music_session", { name, draft });
}

export function saveDraft(id: string, draft: MusicDraft) {
  return invoke<void>("save_music_draft", { id, draft });
}

export function renameSession(id: string, name: string) {
  return invoke<void>("rename_music_session", { id, name });
}

export function deleteSession(id: string) {
  return invoke<void>("delete_music_session", { id });
}

export function keepTake(id: string, number: number, kept: boolean) {
  return invoke<void>("keep_music_take", { id, number, kept });
}

/** Removes takes and deletes their audio; returns the session as it is now. */
export function removeTakes(id: string, numbers: number[]) {
  return invoke<MusicSession>("remove_music_takes", { id, numbers });
}

/** A finished take was filed with a session. */
export function onSessionChanged(handler: (id: string) => void) {
  return listen<string>("music://sessions", (event) => handler(event.payload));
}
