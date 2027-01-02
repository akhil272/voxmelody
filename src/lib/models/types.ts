/** "tool" helps the studios, such as the listening check. */
export type ModelKind = "voice" | "music" | "transcribe" | "tool";
/** The kinds a studio is built on. */
export type StudioKind = Exclude<ModelKind, "tool">;
export type PackState = "available" | "downloading" | "paused" | "installed";
export type ModelError =
  | "unknownPack"
  | "network"
  | "corrupt"
  | "diskFull"
  | "storage"
  | "locationMissing"
  | "paused"
  | "licence";

export interface PackStatus {
  id: string;
  state: PackState;
  downloadedBytes: number;
  totalBytes: number;
  downloadBytes: number;
  error: ModelError | null;
}

export interface VoiceModel {
  family: "kokoro" | "kitten" | "supertonic" | "pocket" | "zonos3" | "qwen3_tts" | "index_tts2" | "gradium_phonon" | "ming3_tts";
  /** Graphics memory it uses on the card; zero for a model that stays on the processor. */
  graphicsMemory?: number;
  /** False for models whose pace cannot be set. */
  speed?: boolean;
  /** How a sentence can be said, for expressive voices. */
  delivery?: DeliveryOptions | null;
  /** The languages a voice from My Voices speaks with this model; empty when it speaks none. */
  recordedLanguages?: string[];
}

/** The delivery choices an expressive model can tell apart. */
export interface DeliveryOptions {
  choices: string[];
  intensity: boolean;
  instruction: boolean;
}

/** A licence with conditions to accept before downloading. */
export interface Conditions {
  licence: string;
  /** The pinned commit of the licence that is shown. */
  version: string;
  url: string;
}

export interface MusicModel {
  /** Zero when there are no quality steps to choose. */
  steps: number;
  guidance: boolean;
  /** What the model makes, and which controls it follows. */
  instrumental: boolean;
  song: boolean;
  tempo: boolean;
  language: boolean;
  creativity: boolean;
  /** Graphics memory below which the processor is used. */
  graphicsMemory: number;
}

export interface TranscribeModel {
  runtime: "tinyAsr" | "whisper";
  /** Writes text while someone speaks. */
  live: boolean;
  /** Graphics memory below which the processor is used; zero when it never uses the card. */
  graphicsMemory: number;
}

export type RunsOn = "processor" | "either" | "graphics";
/** How a model suits this computer. */
export type ModelFit = "well" | "slowly" | "memory";

/** Why a model falls back to the processor. */
export type SlowReason = "noGraphics" | "smallGraphics" | "avoided";

/** How a model suits this computer, and why. */
export interface FitReport {
  fit: ModelFit;
  /** A sentence on why, for a model that is slow or cannot run here. */
  reason: string | null;
  /** How long a minute of audio takes, when that was measured. */
  estimate: string | null;
}

export interface ModelInfo {
  id: string;
  kind: ModelKind;
  name: string;
  author: string;
  /** As YYYY-MM-DD. */
  released: string;
  licence: string;
  restricted: boolean;
  pageUrl: string;
  parameters: string;
  precision: string;
  languages: string[];
  recommendedMemory: number;
  runsOn: RunsOn;
  /** Seconds of rendering per second of audio on the test PC's processor, where measured. */
  processorSeconds: number | null;
  /** Packs of one family differ only in size or language and are shown as one model. */
  family: string | null;
  variant: string | null;
  variantOrder: number | null;
  voice: VoiceModel | null;
  music: MusicModel | null;
  transcribe?: TranscribeModel | null;
  /** A model that hears speech back, for the listening check. */
  listening: { family: string; file: string } | null;
  /** A model that makes a voice from a description, for My Voices. */
  design?: { family: string; file: string } | null;
  /** A model that takes noise and room echo out of a voice recording, for My Voices. */
  cleanup?: { family: string; file: string } | null;
  /** Conditions to accept before downloading; null for open licences. */
  conditions: Conditions | null;
}

export type ModelSize = "any" | "small" | "medium" | "large";
export type ModelSort = "recommended" | "newest" | "smallest" | "name";

export interface ModelFilter {
  search: string;
  kind: ModelKind | "all";
  licence: string;
  size: ModelSize;
  sort: ModelSort;
  favourites: boolean;
}

export interface LocationStatus {
  path: string;
  isDefault: boolean;
  available: boolean;
  movePercent: number | null;
}

export interface SystemInfo {
  memoryBytes: number;
  freeDiskBytes: number | null;
  cpuThreads: number;
  physicalCores: number;
}

export interface Graphics {
  name: string;
  memoryBytes: number;
  freeBytes: number;
  /** Built into the processor, sharing system memory. */
  integrated: boolean;
}
