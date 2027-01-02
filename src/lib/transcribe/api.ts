import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";
import type {
  HeardText,
  LineEdit,
  OpenTranscript,
  TranscribeSettings,
  Transcript,
  TranscriptExport,
  WrittenText,
} from "./types.js";

/** Asks for a file and starts writing it down; null when the picker is closed. */
export function transcribeFile(settings: TranscribeSettings) {
  return invoke<Transcript | null>("transcribe_file", { settings });
}

/** Starts writing down the file that was dropped on the window. */
export function transcribeDropped(settings: TranscribeSettings) {
  return invoke<Transcript | null>("transcribe_dropped", { settings });
}

/** Writes a transcript again with these settings. */
export function transcribeAgain(id: string, settings: TranscribeSettings) {
  return invoke<Transcript>("transcribe_again", { id, settings });
}

/** Most recently changed first. */
export function listTranscripts() {
  return invoke<Transcript[]>("list_transcripts");
}

export function openTranscript(id: string) {
  return invoke<OpenTranscript>("open_transcript", { id });
}

export function renameTranscript(id: string, title: string) {
  return invoke<void>("rename_transcript", { id, title });
}

export function deleteTranscript(id: string) {
  return invoke<void>("delete_transcript", { id });
}

/** Where its recording is on disk. */
export function transcriptSource(id: string) {
  return invoke<string>("transcript_source", { id });
}

/** The transcript after the change, and the line to go on in. */
export function editTranscript(id: string, edit: LineEdit) {
  return invoke<[OpenTranscript, number | null]>("edit_transcript", { id, edit });
}

/** The whole text in paragraphs, without times. */
export function transcriptScript(id: string) {
  return invoke<string>("transcript_script", { id });
}

/** False when the save dialog is closed. */
export function exportTranscript(id: string, choices: TranscriptExport) {
  return invoke<boolean>("export_transcript", { id, choices });
}

export function startRecording(settings: TranscribeSettings) {
  return invoke<Transcript>("start_recording", { settings });
}

/** 16 kHz mono 16-bit samples. */
export function pushRecording(samples: ArrayBuffer) {
  return invoke<void>("push_recording", samples);
}

export function stopRecording() {
  return invoke<Transcript>("stop_recording");
}

export function onTranscriptChanged(handler: (transcript: Transcript) => void) {
  return listen<Transcript>("transcripts://changed", ({ payload }) => handler(payload));
}

export function onWritten(handler: (written: WrittenText) => void) {
  return listen<WrittenText>("transcribe://text", ({ payload }) => handler(payload));
}

export function onHeard(handler: (heard: HeardText) => void) {
  return listen<HeardText>("transcribe://live", ({ payload }) => handler(payload));
}

/** Files are held over the window, or were taken away again. */
export function onDrag(handler: (over: boolean) => void) {
  return listen<boolean>("transcribe://drag", ({ payload }) => handler(payload));
}

export function onDropped(handler: () => void) {
  return listen("transcribe://dropped", handler);
}
