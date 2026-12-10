import type { MusicGuide, MusicMode, Processor, SongSection } from "#lib/music/types.js";
import { COPY } from "./copy.js";
import { LANGUAGE_LABELS } from "./voice.js";

export const MAX_PROMPT_LENGTH = 500;
export const DEFAULT_LENGTH = 30;
export const LENGTH = { min: 10, max: 240, step: 5 };
export const MUSIC_MODES: { value: MusicMode; label: string }[] = [
  { value: "instrumental", label: COPY.music.modes.instrumental },
  { value: "song", label: COPY.music.modes.song },
];

export const MAX_LYRICS_LENGTH = 2500;
export const SONG_LENGTH = { min: 10, max: 240, step: 5 };
export const DEFAULT_SONG_LENGTH = 60;
/** Zero fits a song to its lyrics. */
export const AUTO_LENGTH = 0;

/** Duration choices; Custom opens a slider. Select values cannot be empty. */
export const CUSTOM_LENGTH = "custom";
export const FIT_LYRICS = "auto";
export const INSTRUMENTAL_LENGTHS = [10, 15, 30, 60, 90, 120, 180, 240];
export const SONG_LENGTHS = [10, 15, 30, 60, 90, 120, 180, 240];

export const SONG_SECTIONS: { value: SongSection; label: string }[] = [
  { value: "intro", label: COPY.music.sections.intro },
  { value: "verse", label: COPY.music.sections.verse },
  { value: "chorus", label: COPY.music.sections.chorus },
  { value: "bridge", label: COPY.music.sections.bridge },
  { value: "outro", label: COPY.music.sections.outro },
];

/** The models read section names in English. */
export const SECTION_TAGS: Record<SongSection, string> = {
  intro: "[Intro]",
  verse: "[Verse]",
  chorus: "[Chorus]",
  bridge: "[Bridge]",
  outro: "[Outro]",
};

/** Select values cannot be empty. */
export const AUTO_LANGUAGE = "auto";
export const SONG_LANGUAGES = [
  { value: AUTO_LANGUAGE, label: COPY.music.auto },
  ...["en", "fr", "de", "it", "ko", "pl", "pt", "es", "tr"].map((value) => ({ value, label: LANGUAGE_LABELS[value] })),
];

export const AUTO_BPM = 0;
export const BPM = { min: 60, max: 200 };

/** Select values cannot be empty. */
export const AUTO_KEY = "auto";
const NOTES = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
const MODES = ["major", "minor"];

export const MUSIC_KEYS = [
  { value: AUTO_KEY, label: COPY.music.auto },
  ...NOTES.flatMap((note) =>
    MODES.map((mode) => ({
      value: `${note} ${mode}`,
      label: `${note.replace("#", "♯").replace("b", "♭")} ${mode}`,
    })),
  ),
];

export const CREATIVITY = { min: 0.3, max: 1.3, step: 0.05 };
export const DEFAULT_CREATIVITY = 0.85;
export const MUSIC_STEPS = { min: 4, max: 100, step: 1 };
export const GUIDANCE = { min: 1, max: 15, step: 0.5 };
export const DEFAULT_GUIDANCE = 1;
export const MAX_SEED = 4294967295;

export const PROCESSORS: { value: Processor; label: string }[] = [
  { value: "auto", label: COPY.music.processors.auto },
  { value: "cpu", label: COPY.music.processors.cpu },
];

/** How each music model likes to be described, for its examples and tip. */
export const MUSIC_GUIDES: Record<string, MusicGuide> = {
  music: "aceStep",
  "ace-step-turbo-hq": "aceStep",
  "ace-step-sft": "aceStep",
  "ace-step-xl": "aceStep",
  "magenta-rt2-small": "magenta",
  "magenta-rt2-base": "magenta",
  "heartmula-3b": "heartmula",
};
export const DEFAULT_GUIDE: MusicGuide = "aceStep";

/** As long as Rust keeps a session's name. */
export const MAX_SESSION_NAME = 70;
/** Sessions listed in the session menu. */
export const RECENT_SESSIONS = 5;
/** How long Restore stays offered after an example replaces a description. */
export const RESTORE_MS = 8000;
