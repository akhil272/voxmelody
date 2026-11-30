export type CloseAction = "ask" | "background" | "quit";
export type LoadSetting = "auto" | "light" | "balanced" | "full";

export interface Preferences {
  advanced: boolean;
  voiceModel: string;
  musicModel: string;
  favourites: string[];
  closeAction: CloseAction;
  keepAwake: boolean;
  load: LoadSetting;
  /** Music is made on the processor even when a graphics card could help. */
  avoidGraphics: boolean;
  /** The chosen size of each model family, by family. */
  variants: Record<string, string>;
  /** Voices chosen in Voice Studio, newest first, as `family/voice`. */
  recentVoices: string[];
}
