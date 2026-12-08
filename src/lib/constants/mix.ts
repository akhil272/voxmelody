import { COPY } from "./copy.js";

export const DEFAULT_MUSIC_VOLUME = 50;
export const DEFAULT_INTRO = 2;
export const DEFAULT_OUTRO = 3;
export const DEFAULT_LIFT = "balanced";
export const MUSIC_VOLUME = { min: 0, max: 100, step: 5 };
export const INTRO = { min: 0, max: 10, step: 1 };
export const OUTRO = { min: 1, max: 10, step: 1 };
/** How long settings rest before the preview mixes again, so a slider drag mixes once. */
export const PREVIEW_DELAY_MS = 300;
export const LIFT_OPTIONS = [
  { value: "subtle", label: COPY.mix.lifts.subtle },
  { value: "balanced", label: COPY.mix.lifts.balanced },
  { value: "strong", label: COPY.mix.lifts.strong },
];
