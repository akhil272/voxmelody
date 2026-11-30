import { isTauri } from "@tauri-apps/api/core";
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
  });

  advanced = $derived(this.#values.advanced);
  closeAction = $derived(this.#values.closeAction);
  keepAwake = $derived(this.#values.keepAwake);
  load = $derived(this.#values.load);
  avoidGraphics = $derived(this.#values.avoidGraphics);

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

  isFavourite(id: string) {
    return this.#values.favourites.includes(id);
  }

  toggleFavourite(id: string) {
    const { favourites } = this.#values;
    this.#change({ favourites: this.isFavourite(id) ? favourites.filter((item) => item !== id) : [...favourites, id] });
  }

  #change(values: Partial<Preferences>) {
    this.#values = { ...this.#values, ...values };
    // The choice still applies until the app closes when it cannot be saved.
    if (isTauri()) void api.savePreferences($state.snapshot(this.#values)).catch(() => undefined);
  }
}

export const preferences = new PreferenceStore();
