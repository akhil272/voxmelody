import { AUDIOBOOK_BITRATE } from "#lib/constants.js";
import type { AudiobookIssue, ExportChoices } from "#lib/projects/types.js";

/** What would keep these files from suiting audiobook platforms; empty when they are ready. */
export function audiobookIssues(choices: ExportChoices): AudiobookIssue[] {
  const issues: AudiobookIssue[] = [];
  if (choices.format === "wav" || choices.format === "flac") issues.push("format");
  if (choices.format === "mp3" && choices.bitrate < AUDIOBOOK_BITRATE) issues.push("bitrate");
  if (choices.loudness !== "audiobook") issues.push("loudness");
  if (!choices.roomTone) issues.push("roomTone");
  return issues;
}

/** The same choices, prepared: Audiobook loudness, room tone, and a format platforms take. */
export function fixAudiobook(choices: ExportChoices): ExportChoices {
  const format = choices.format === "wav" || choices.format === "flac" ? "mp3" : choices.format;
  const bitrate = format === "mp3" ? Math.max(choices.bitrate, AUDIOBOOK_BITRATE) : choices.bitrate;
  return { ...choices, format, bitrate, loudness: "audiobook", roomTone: true };
}
