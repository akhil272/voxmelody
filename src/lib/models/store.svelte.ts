import { isTauri } from "@tauri-apps/api/core";
import { preferences } from "#lib/preferences/store.svelte.js";
import { byRecordedLanguages, groupFamilies, pickVariant, toModelError } from "#lib/utils.js";
import * as api from "./api.js";
import type { Graphics, LocationStatus, ModelError, ModelInfo, ModelKind, PackStatus, SystemInfo } from "./types.js";

class ModelStore {
  catalog = $state<ModelInfo[]>([]);
  packs = $state<Partial<Record<string, PackStatus>>>({});
  system = $state<SystemInfo | null>(null);
  graphics = $state<Graphics | null>(null);
  location = $state<LocationStatus | null>(null);
  locationError = $state<ModelError | null>(null);
  /** Models whose licence conditions were accepted. */
  accepted = $state<string[]>([]);

  /** The model My Voices uses: an installed one that speaks them, else the one to get. */
  cloning = $derived(
    byRecordedLanguages(this.catalog.filter((model) => this.isInstalled(model.id)))[0] ??
      byRecordedLanguages(this.catalog.filter((model) => !model.conditions))[0],
  );

  /** The models that design voices and clean up recordings, for My Voices. */
  designer = $derived(this.catalog.find((model) => !!model.design));
  cleaner = $derived(this.catalog.find((model) => !!model.cleanup));

  /** Every language a voice from My Voices can speak with the installed models. */
  recordedLanguages = $derived([
    ...new Set(
      this.catalog.filter((model) => this.isInstalled(model.id)).flatMap((model) => model.voice?.recordedLanguages ?? []),
    ),
  ]);

  /** Answered when a download ends, however it ended. */
  #waiters = new Map<string, (() => void)[]>();

  async init() {
    if (!isTauri()) return;
    // Subscribe first so no update is missed between listing and listening.
    await api.onPackStatus((status) => this.#apply(status));
    await api.onLocation((status) => (this.location = status));
    this.location = await api.getLocation();
    this.catalog = await api.listModels();
    this.accepted = await api.acceptedLicences();
    await this.#refreshPacks();
    await this.refreshSystem();
  }

  find(id: string) {
    return this.catalog.find((model) => model.id === id);
  }

  isInstalled(id: string) {
    return this.packs[id]?.state === "installed";
  }

  /** Installed models of a kind, optionally only those that fit. */
  installed(kind: ModelKind, fits: (model: ModelInfo) => boolean = () => true) {
    return this.catalog.filter((model) => model.kind === kind && this.isInstalled(model.id) && fits(model));
  }

  /** The sizes of a model's family, or the model alone. */
  variants(model: ModelInfo) {
    if (!model.family) return [model];
    return groupFamilies(this.catalog.filter((other) => other.family === model.family))[0] ?? [model];
  }

  /** The chosen size of a family among `variants`, or the first. */
  chosenVariant(variants: ModelInfo[]) {
    const family = variants[0]?.family;
    return pickVariant(variants, family ? preferences.variant(family) : undefined);
  }

  /** Installed models of a kind with one entry per family: its chosen size when installed. */
  installedFamilies(kind: ModelKind, fits?: (model: ModelInfo) => boolean) {
    return groupFamilies(this.installed(kind, fits)).map((sizes) => this.chosenVariant(sizes));
  }

  /** The first model of a kind; never one with licence conditions. */
  recommended(kind: ModelKind) {
    return this.catalog.find((model) => model.kind === kind && !model.conditions);
  }

  /** The model that generates, if any that fits is installed. */
  selected(kind: ModelKind, fits?: (model: ModelInfo) => boolean) {
    const installed = this.installed(kind, fits);
    return installed.find((model) => model.id === preferences.model(kind)) ?? installed[0];
  }

  async #refreshSizes() {
    for (const { id, downloadBytes } of await api.listPacks()) {
      const pack = this.packs[id];
      if (pack) pack.downloadBytes = downloadBytes;
    }
  }

  async #refreshPacks() {
    for (const status of await api.listPacks()) this.packs[status.id] = status;
  }

  async refreshSystem() {
    this.system = await api.getSystemInfo();
  }

  async loadGraphics() {
    if (isTauri()) this.graphics = await api.getGraphics();
  }

  download(id: string) {
    return this.#run(id, api.downloadPack);
  }

  /** Resolves once a pack is no longer downloading. */
  settled(id: string) {
    if (this.packs[id]?.state !== "downloading") return Promise.resolve();
    return new Promise<void>((resolve) => this.#waiters.set(id, [...(this.#waiters.get(id) ?? []), resolve]));
  }

  /** Accepts a model's licence conditions, then downloads it. */
  async accept(id: string, version: string) {
    await api.acceptLicence(id, version);
    this.accepted = await api.acceptedLicences();
  }

  async acceptAndDownload(id: string, version: string) {
    await this.accept(id, version);
    return this.download(id);
  }

  /** An installed model whose conditions still need accepting before it is used. */
  needsAcceptance(model: ModelInfo) {
    return !!model.conditions && !this.accepted.includes(model.id);
  }

  pause(id: string) {
    return this.#run(id, api.pausePack);
  }

  remove(id: string) {
    return this.#run(id, api.removePack);
  }

  changeLocation() {
    return this.#relocate(api.changeLocation);
  }

  restoreLocation() {
    return this.#relocate(api.restoreLocation);
  }

  async #relocate(action: () => Promise<void>) {
    this.locationError = null;
    try {
      await action();
      await this.refreshSystem();
    } catch (error) {
      this.locationError = toModelError(error);
    }
  }

  #apply(status: PackStatus) {
    const finished = this.packs[status.id]?.state !== status.state;
    this.packs[status.id] = status;
    if (status.state !== "downloading") {
      for (const resolve of this.#waiters.get(status.id) ?? []) resolve();
      this.#waiters.delete(status.id);
    }
    if (!finished || !this.system) return;
    void this.refreshSystem();
    // Sizes left to download depend on what is installed.
    if (status.state === "installed" || status.state === "available") void this.#refreshSizes();
  }

  async #run(id: string, action: (id: string) => Promise<void>) {
    this.#setError(id, null);
    try {
      await action(id);
    } catch (error) {
      this.#setError(id, toModelError(error));
    }
  }

  #setError(id: string, error: ModelError | null) {
    const pack = this.packs[id];
    if (pack) pack.error = error;
  }
}

export const models = new ModelStore();
