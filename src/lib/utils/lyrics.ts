import { SECTION_TAGS } from "#lib/constants.js";
import type { SongSection } from "#lib/music/types.js";
import { insertText } from "./music.js";

/** Starts a section at the cursor, on a line of its own. */
export function addSection(lyrics: string, section: SongSection, start = lyrics.length, end = start) {
  return insertText(lyrics, start, end, SECTION_TAGS[section], "\n");
}

/** True when there is something to sing besides section names. */
export function hasLyrics(lyrics: string) {
  return lyrics.split("\n").some((line) => /[\p{L}\p{N}]/u.test(line) && !line.trim().startsWith("["));
}
