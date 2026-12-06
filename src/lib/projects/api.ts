import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import { readTakeClip, toAudioUrl, type ImportedScript } from "#lib/utils.js";
import type {
  Dialogue,
  ExportChoices,
  SpeakerChange,
  OwnChange,
  Project,
  ProjectMode,
  ProjectSummary,
  ProjectVoice,
  Rule,
  TakeClip,
  TakeView,
  VersionView,
  WordScope,
  WordsView,
} from "./types.js";

/** The given project, or the last one; null when there is none. */
export function openProject(id: string | null) {
  return invoke<Project | null>("open_project", { id });
}

/** Saves the script and voice, and the mode when it is given; null when an unsaved project is still empty. */
export function saveProject(id: string | null, script: string, voice: ProjectVoice, mode?: ProjectMode) {
  return invoke<Project | null>("save_project", { request: { id, script, voice, mode } });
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

/** A sentence's takes, oldest first. */
export function listTakes(id: string, sentence: number) {
  return invoke<TakeView[]>("list_takes", { id, sentence });
}

/** Plays one of a sentence's takes, bringing back the settings it was made with. */
export function chooseTake(id: string, sentence: number, key: string) {
  return invoke<Project>("choose_take", { id, sentence, key });
}

export function removeTake(id: string, sentence: number, key: string) {
  return invoke<Project>("remove_take", { id, sentence, key });
}

export function keepTake(id: string, key: string, keep: boolean) {
  return invoke<Project>("keep_take", { id, key, keep });
}

/** One take, with the sentences either side when `context` is set. Revoke its address after use. */
export async function loadTakeClip(id: string, sentence: number, key: string, context: boolean): Promise<TakeClip> {
  return readTakeClip(await invoke<ArrayBuffer>("read_take_clip", { id, sentence, key, context }));
}

/** Queues new readings of some sentences; one plays at once, more wait to be compared. */
/** Marks flagged sentences as fine until their text changes. */
export function markFine(id: string, sentences: number[]) {
  return invoke<void>("mark_fine", { id, sentences });
}

/** Hears the project's unheard takes when the computer is free. */
export function listenProject(id: string) {
  return invoke<void>("listen_project", { id });
}

/** Reads a DOCX or EPUB book into a script with its chapter headings. */
export async function readDocument(file: File) {
  const data = new Uint8Array(await file.arrayBuffer());
  return invoke<ImportedScript>("read_document", data, { headers: { name: encodeURIComponent(file.name) } });
}

export function newTakes(id: string, sentences: number[], count: number) {
  return invoke<number>("new_takes", { id, sentences, count });
}

/** Newest first. */
export function listVersions(id: string) {
  return invoke<VersionView[]>("list_versions", { id });
}

/** A playable address for a version as it sounded. Revoke it after use. */
export async function loadVersion(id: string, version: number) {
  return toAudioUrl(await invoke<ArrayBuffer>("read_version_audio", { id, version }));
}

/** Brings back a version as a new one; the project as it was stays in the list. */
export function restoreVersion(id: string, version: number) {
  return invoke<Project>("restore_version", { id, version });
}

/** The project's words and everyone's; without a project, only everyone's. */
export function listWords(id: string | null) {
  return invoke<WordsView>("list_words", { id });
}

/** Saves how a word is said; returns the project as it now sounds, when one is open. */
export function saveWord(id: string | null, rule: Rule, scope: WordScope, previous: string | null) {
  return invoke<Project | null>("save_word", { id, rule, scope, previous });
}

export function removeWord(id: string | null, word: string, scope: WordScope) {
  return invoke<Project | null>("remove_word", { id, word, scope });
}

/** Queues one sentence with a word said the new way, before it is saved. */
export function hearWord(id: string, sentence: number, rule: Rule) {
  return invoke<number>("hear_word", { id, sentence, rule });
}

/** Seconds a voice takes per character at normal speed; null before it has spoken here. */
export function speakingRate(model: string, voice: string) {
  return invoke<number | null>("speaking_rate", { model, voice });
}

/** Keeps an imported script's headings as chapter markers, replacing or adding to them. */
export function setChapters(id: string, chapters: string[], add: boolean) {
  return invoke<void>("set_chapters", { id, chapters, add });
}

/** Runs when a project's sentences or render change, with its id. */
export function onProjectChanged(handler: (id: string) => void) {
  return listen<string>("projects://changed", (event) => handler(event.payload));
}

/**
 * Exports audio, and captions if chosen, after asking where to save; null when that is closed.
 * `anyway` exports audio that no longer matches the script.
 */
export function exportProject(id: string, choices: ExportChoices, sentences: number[], anyway: boolean) {
  return invoke<{ files: number } | null>("export_project", { request: { id, choices, sentences, anyway } });
}

/** Adds a speaker with a voice; the first one also makes the project's voice `narrator`. */
export function addSpeaker(id: string, name: string, narrator: string, model: string, voice: string) {
  return invoke<Project>("add_speaker", { id, name, narrator, model, voice });
}

export function changeSpeaker(id: string, speaker: number, change: SpeakerChange) {
  return invoke<Project>("change_speaker", { id, speaker, change });
}

/** Removes a speaker and gives their lines to `to`. */
export function removeSpeaker(id: string, speaker: number, to: number) {
  return invoke<Project>("remove_speaker", { id, speaker, to });
}

/** Gives the paragraphs of these sentences to a speaker. */
export function setSpeaker(id: string, ids: number[], speaker: number) {
  return invoke<Project>("set_speaker", { id, ids, speaker });
}

/** Replaces a labelled script with its lines, with a voice for each speaker. */
export function setUpDialogue(id: string, dialogue: Dialogue, voices: { model: string; voice: string }[]) {
  const speakers = dialogue.names.map((name, index) => ({ name, ...voices[index] }));
  return invoke<Project>("set_up_dialogue", { id, script: dialogue.script, speakers, paragraphs: dialogue.paragraphs });
}

/** Speaks speakers' lines together as a conversation, or one at a time. */
export function setNatural(id: string, on: boolean) {
  return invoke<void>("set_natural", { id, on });
}

/** The offer to set up speakers is not shown again for this project. */
export function dismissDialogue(id: string) {
  return invoke<void>("dismiss_dialogue", { id });
}
