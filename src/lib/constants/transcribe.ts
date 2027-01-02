import type { SubtitleStyle, TranscribeError, TranscriptExport, TranscriptFormat } from "#lib/transcribe/types.js";

export const CAPTURE_RATE = 16_000;
export const CAPTURE_WORKLET = "/worklets/capture.js";
/** Microphone levels drawn while recording, ten a second. */
export const SHOWN_LEVELS = 120;
/** The language choice that leaves it to the model; no choice yet is an empty one. */
export const DETECT_LANGUAGE = "detect";
/** Problems of the file itself, which trying again does not solve. */
export const FILE_PROBLEMS: TranscribeError[] = ["source", "format", "noAudio"];
export const RECENT_TRANSCRIPTS = 5;
export const BEAM = { min: 1, max: 10, step: 1 };
/** What the model uses when nothing was chosen. */
export const DEFAULT_BEAM = 5;
export const MAX_TERMS = 200;
export const MAX_TERM_LENGTH = 60;
export const TRANSCRIPT_FORMATS: TranscriptFormat[] = ["txt", "srt", "vtt"];
export const ADVANCED_TRANSCRIPT_FORMATS: TranscriptFormat[] = [...TRANSCRIPT_FORMATS, "json"];
export const SUBTITLE_STYLES: SubtitleStyle[] = ["standard", "short"];
export const DEFAULT_TRANSCRIPT_EXPORT: TranscriptExport = { format: "txt", style: "standard", times: false };
