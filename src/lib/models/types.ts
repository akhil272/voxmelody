export type ModelKind = "voice" | "music";
export type PackState = "available" | "downloading" | "paused" | "installed";
export type ModelError = "unknownPack" | "network" | "corrupt" | "diskFull" | "storage" | "locationMissing" | "paused";

export interface PackStatus {
  id: string;
  state: PackState;
  downloadedBytes: number;
  totalBytes: number;
  downloadBytes: number;
  error: ModelError | null;
}

export interface VoiceModel {
  family: "kokoro" | "kitten" | "supertonic" | "pocket";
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

export type RunsOn = "processor" | "either" | "graphics";
/** How a model suits this computer. */
export type ModelFit = "well" | "slowly" | "memory";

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
  /** Packs of one family differ only in size and are shown as one model. */
  family: string | null;
  variant: string | null;
  variantOrder: number | null;
  voice: VoiceModel | null;
  music: MusicModel | null;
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
