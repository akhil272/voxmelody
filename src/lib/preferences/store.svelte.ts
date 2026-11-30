import { isTauri } from "@tauri-apps/api/core";
import { RECENT_VOICES } from "#lib/constants.js";
import type { ModelKind } from "#lib/models/types.js";
import * as api from "./api.js";
import type { CloseAction, LoadSetting, Preferences } from "./types.js";

class PreferenceStore {
  #values = $state<Preferences>({
    advanced: false,
    voiceModel: "",
    musicModel: "",
    favourites: [],
    closeAction: "ask",
    keepAwake: false,
    load: "auto",
    avoidGraphics: false,
    variants: {},
    recentVoices: [],
  });

  advanced = $derived(this.#values.advanced);
  closeAction = $derived(this.#values.closeAction);
  keepAwake = $derived(this.#values.keepAwake);
  load = $derived(this.#values.load);
  avoidGraphics = $derived(this.#values.avoidGraphics);
  recentVoices = $derived(this.#values.recentVoices);

  async init() {
    if (isTauri()) this.#values = await api.readPreferences();
  }

  setAdvanced(advanced: boolean) {
    this.#change({ advanced });
  }

  setCloseAction(closeAction: CloseAction) {
    this.#change({ closeAction });
  }

  setKeepAwake(keepAwake: boolean) {
    this.#change({ keepAwake });
  }

  setLoad(load: LoadSetting) {
    this.#change({ load });
  }

  setAvoidGraphics(avoidGraphics: boolean) {
    this.#change({ avoidGraphics });
  }

  model(kind: ModelKind) {
    return kind === "voice" ? this.#values.voiceModel : this.#values.musicModel;
  }

  setModel(kind: ModelKind, id: string) {
    this.#change(kind === "voice" ? { voiceModel: id } : { musicModel: id });
  }

  /** `aliases` are older ids for the same model, such as one size of a family. */
  isFavourite(id: string, aliases: string[] = []) {
    return [id, ...aliases].some((item) => this.#values.favourites.includes(item));
  }

  toggleFavourite(id: string, aliases: string[] = []) {
    const { favourites } = this.#values;
    const ids = [id, ...aliases];
    const next = this.isFavourite(id, aliases) ? favourites.filter((item) => !ids.includes(item)) : [...favourites, id];
    this.#change({ favourites: next });
  }

  /** The chosen size of a family, if one was chosen. */
  variant(family: string): string | undefined {
    return this.#values.variants[family];
  }

  /** Chooses a family's size. `follow` moves the studio to it, when the studio uses that family. */
  setVariant(kind: ModelKind, family: string, id: string, follow: boolean) {
    const variants = { ...this.#values.variants, [family]: id };
    const model = kind === "voice" ? { voiceModel: id } : { musicModel: id };
    this.#change(follow ? { variants, ...model } : { variants });
  }

  /** Moves a voice to the front of the recent voices. */
  useVoice(key: string) {
    const recentVoices = [key, ...this.#values.recentVoices.filter((item) => item !== key)].slice(0, RECENT_VOICES);
    this.#change({ recentVoices });
  }

  #change(values: Partial<Preferences>) {
    this.#values = { ...this.#values, ...values };
    // The choice still applies until the app closes when it cannot be saved.
    if (isTauri()) void api.savePreferences($state.snapshot(this.#values)).catch(() => undefined);
  }
}

export const preferences = new PreferenceStore();
