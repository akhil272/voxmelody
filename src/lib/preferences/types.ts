export type CloseAction = "ask" | "background" | "quit";

export interface Preferences {
  advanced: boolean;
  voiceModel: string;
  musicModel: string;
  favourites: string[];
  closeAction: CloseAction;
  keepAwake: boolean;
}
