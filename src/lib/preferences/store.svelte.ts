import { isTauri } from "@tauri-apps/api/core";
import { RECENT_VOICES } from "#lib/constants.js";
import type { ModelKind, StudioKind } from "#lib/models/types.js";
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
    lightOnBattery: false,
    variants: {},
    recentVoices: [],
    retryMisread: false,
    listeningOffered: false,
  });

  advanced = $derived(this.#values.advanced);
  closeAction = $derived(this.#values.closeAction);
  keepAwake = $derived(this.#values.keepAwake);
  load = $derived(this.#values.load);
  avoidGraphics = $derived(this.#values.avoidGraphics);
  lightOnBattery = $derived(this.#values.lightOnBattery);
  recentVoices = $derived(this.#values.recentVoices);
  retryMisread = $derived(this.#values.retryMisread);
  listeningOffered = $derived(this.#values.listeningOffered);

  async init() {
    if (isTauri()) this.#values = await api.readPreferences();
  }

  setAdvanced(advanced: boolean) {
    this.#change({ advanced });
  }

  setRetryMisread(retryMisread: boolean) {
    this.#change({ retryMisread });
  }

  /** The listening check offer is shown once. */
  setListeningOffered() {
    this.#change({ listeningOffered: true });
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

  setLightOnBattery(lightOnBattery: boolean) {
    this.#change({ lightOnBattery });
  }

  /** The chosen model of a kind; tools are never chosen, only installed. */
  model(kind: ModelKind) {
    return kind === "voice" ? this.#values.voiceModel : kind === "music" ? this.#values.musicModel : "";
  }

  setModel(kind: StudioKind, id: string) {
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
    const model = kind === "voice" ? { voiceModel: id } : kind === "music" ? { musicModel: id } : {};
    this.#change(follow ? { variants, ...model } : { variants });
  }

  /** Moves a voice to the front of the recent voices. */
  useVoice(key: string) {
    const recentVoices = [key, ...this.#values.recentVoices.filter((item) => item !== key)].slice(0, RECENT_VOICES);
    this.#change({ recentVoices });
  }

  #change(values: Partial<Preferences>) {
    // Changed in place, so only what reads a changed setting updates: starring a voice never rebuilds every list.
    Object.assign(this.#values, values);
    // The choice still applies until the app closes when it cannot be saved.
    if (isTauri()) void api.savePreferences($state.snapshot(this.#values)).catch(() => undefined);
  }
}

export const preferences = new PreferenceStore();
