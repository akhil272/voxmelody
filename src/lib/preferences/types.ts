import type { TranscribeSettings } from "#lib/transcribe/types.js";

export type CloseAction = "ask" | "background" | "quit";
export type LoadSetting = "auto" | "light" | "balanced" | "full";

export interface Preferences {
  advanced: boolean;
  voiceModel: string;
  musicModel: string;
  /** How recordings are written down, as chosen last. */
  transcribe: TranscribeSettings;
  favourites: string[];
  closeAction: CloseAction;
  keepAwake: boolean;
  load: LoadSetting;
  /** Music is made on the processor even when a graphics card could help. */
  avoidGraphics: boolean;
  /** A manual load setting gives way to Light on battery, as Auto always does. */
  lightOnBattery: boolean;
  /** The chosen size of each model family, by family. */
  variants: Record<string, string>;
  /** Voices chosen in Voice Studio, newest first, as `family/voice`. */
  recentVoices: string[];
  /** A sentence the listening check flags gets new takes, up to three in all, for voices that vary. */
  retryMisread: boolean;
  /** The listening check was offered in Voice Studio once. */
  listeningOffered: boolean;
}
