/**
 * Sleeve artwork for Music Studio sessions. A session's id picks one template, one palette and
 * its composition, so the artwork survives a rename and every take of a session shares it.
 */
export type SleeveTemplate = "contours" | "waves" | "record" | "orbits";

export interface SleevePalette {
  /** The sky, from the top-left corner to the bottom-right one. */
  sky: [string, string, string];
  /** The sun or record label, top to bottom. */
  sun: [string, string];
  /** Seven fills, from the farthest layer to the nearest. */
  ramp: [string, string, string, string, string, string, string];
  /** Fine lines drawn over the fills. */
  line: string;
}

export const SLEEVE_TEMPLATES: SleeveTemplate[] = ["contours", "waves", "record", "orbits"];

/** Illustration colours, tuned to read under white type. */
export const SLEEVE_PALETTES: SleevePalette[] = [
  {
    // Dusk violet
    sky: ["#f3c9bb", "#cfb7e3", "#8e80c0"],
    sun: ["#fff3c7", "#edb796"],
    ramp: ["#ab91bc", "#9278aa", "#79649b", "#63518a", "#4a4174", "#39345c", "#282744"],
    line: "rgba(237, 209, 246, 0.55)",
  },
  {
    // Cobalt night
    sky: ["#a9c1f5", "#5f78d8", "#24307a"],
    sun: ["#f8f2d6", "#c8d5ff"],
    ramp: ["#7189dc", "#5c72c9", "#485db4", "#36489c", "#293a83", "#1e2c66", "#141d48"],
    line: "rgba(205, 220, 255, 0.5)",
  },
  {
    // Ember
    sky: ["#ffd9a8", "#f29b77", "#b0507a"],
    sun: ["#fff6d8", "#ffcf8a"],
    ramp: ["#d9866f", "#c26a63", "#a65358", "#86434f", "#673646", "#4b2a3c", "#321f2f"],
    line: "rgba(255, 222, 200, 0.5)",
  },
  {
    // Sea glass
    sky: ["#d9f1e8", "#9fd3cf", "#4f8fa3"],
    sun: ["#fffbea", "#f6e3b4"],
    ramp: ["#8cc4bd", "#6fadab", "#579498", "#447c86", "#336572", "#25505e", "#193b48"],
    line: "rgba(225, 248, 240, 0.5)",
  },
  {
    // Rose quartz
    sky: ["#fde2e4", "#f6b7c9", "#b38bd1"],
    sun: ["#fffaf0", "#ffd9cf"],
    ramp: ["#e3a3bd", "#cf8bb0", "#b675a3", "#9a6195", "#7c4f83", "#5f406d", "#432f54"],
    line: "rgba(255, 230, 240, 0.5)",
  },
  {
    // Moss
    sky: ["#eef0c8", "#bfd49b", "#6f9a6a"],
    sun: ["#fffbe0", "#f1d98a"],
    ramp: ["#a6c08a", "#8eaa78", "#779366", "#617c56", "#4d6647", "#3a5139", "#283b2b"],
    line: "rgba(240, 248, 220, 0.45)",
  },
  {
    // Sand and ink
    sky: ["#f5ead7", "#e2cfae", "#b89f7c"],
    sun: ["#4a3f5c", "#2b2a33"],
    ramp: ["#c9b18c", "#b39a76", "#9c8463", "#846e52", "#6b5943", "#524535", "#3a3128"],
    line: "rgba(255, 246, 226, 0.45)",
  },
  {
    // Midnight citrus
    sky: ["#3a3f74", "#22264c", "#10122b"],
    sun: ["#f8f3a0", "#f0b955"],
    ramp: ["#46559a", "#3b4889", "#323d78", "#293266", "#212854", "#191f42", "#11162f"],
    line: "rgba(248, 236, 160, 0.35)",
  },
];

/** The drawing's own units; the canvas scales them to its size. */
export const SLEEVE_UNITS = 240;
/** Specks of grain on a full-size sleeve; smaller sleeves get fewer. */
export const SLEEVE_GRAIN = 3900;
