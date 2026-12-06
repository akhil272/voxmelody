import { isTauri } from "@tauri-apps/api/core";
import { DESIGN_VERSIONS } from "#lib/constants.js";
import { toCloneError } from "#lib/utils.js";
import * as api from "./api.js";
import { clones } from "./store.svelte.js";
import type { CloneError, DesignVersion } from "./types.js";

type Version = DesignVersion & { url: string };

/** Design Voice: versions of a described voice, made one after another, and the one kept. */
class DesignStore {
  versions = $state<Version[]>([]);
  /** The version being made, counted from 1; zero when none is. */
  making = $state(0);
  chosen = $state<number | null>(null);
  playing = $state<number | null>(null);
  error = $state<CloneError | null>(null);
  /** The description the versions were made from, which is saved with the voice. */
  #description = "";

  /** Makes every version again; the first can be heard while the others are made. */
  async create(description: string, line: string) {
    this.reset();
    this.#description = description;
    try {
      for (let index = 0; index < DESIGN_VERSIONS; index++) {
        this.making = index + 1;
        const version = await api.designVoice(index, description, line);
        this.versions = [...this.versions, { ...version, url: await api.loadDesign(index) }];
        this.chosen ??= index;
      }
    } catch (error) {
      this.error = toCloneError(error);
    } finally {
      this.making = 0;
    }
  }

  /** Resolves to true when the chosen version was saved to My Voices. */
  async save(name: string) {
    if (this.chosen === null) return false;
    this.error = null;
    try {
      await api.saveDesign(this.chosen, name, this.#description);
      this.reset();
      await clones.reload();
      return true;
    } catch (error) {
      this.error = toCloneError(error);
      return false;
    }
  }

  /** Drops the versions made so far. */
  reset() {
    for (const version of this.versions) URL.revokeObjectURL(version.url);
    this.versions = [];
    this.chosen = null;
    this.playing = null;
    this.error = null;
  }

  async discard() {
    this.reset();
    if (isTauri()) await api.discardDesign();
  }
}

export const design = new DesignStore();
