import { isTauri } from "@tauri-apps/api/core";
import { decodeSample, Recorder, toCloneError } from "#lib/utils.js";
import { voice } from "#lib/voice/store.svelte.js";
import * as api from "./api.js";
import type { CloneConsent, ClonedVoice, CloneError, Sample } from "./types.js";

class CloneStore {
  voices = $state<ClonedVoice[]>([]);
  loaded = $state(false);
  playing = $state<{ id: string; url: string } | null>(null);
  sample = $state<(Sample & { url: string }) | null>(null);
  /** The cleaned copy of the sample, once made; the original stays until the voice is saved. */
  cleaned = $state<(Sample & { url: string }) | null>(null);
  /** Save the cleaned copy rather than the original. */
  useCleaned = $state(false);
  cleaning = $state(false);
  recording = $state(false);
  /** Seconds recorded so far. */
  elapsed = $state(0);
  busy = $state(false);
  error = $state<CloneError | null>(null);
  #recorder = new Recorder((seconds) => (this.elapsed = seconds));

  async refresh() {
    if (!isTauri()) return;
    await this.#run(async () => {
      this.voices = await api.listClones();
    });
    this.loaded = true;
  }

  record() {
    return this.#run(async () => {
      await this.discard();
      this.elapsed = 0;
      this.recording = await this.#recorder.start((audio) => void this.#finish(audio));
    });
  }

  stop() {
    this.#recorder.stop();
  }

  choose(file: File) {
    return this.#run(async () => {
      await this.discard();
      await this.#check(file);
    });
  }

  /** Counts discards, so a clean-up that ends after its recording was dropped is ignored. */
  #sampleRun = 0;

  /** Drops the recording and any that is still being made. */
  async discard() {
    this.#sampleRun++;
    this.cleaning = false;
    this.#recorder.cancel();
    this.recording = false;
    if (this.sample) URL.revokeObjectURL(this.sample.url);
    this.sample = null;
    this.#dropCleaned();
    if (isTauri()) await api.discardSample();
  }

  /** Makes a cleaned copy to compare with the original, and chooses it. */
  clean() {
    this.cleaning = true;
    const run = this.#sampleRun;
    return this.#run(async () => {
      try {
        const cleaned = await api.cleanSample();
        const url = await api.loadSample(true);
        if (run !== this.#sampleRun) {
          URL.revokeObjectURL(url);
          return;
        }
        this.#dropCleaned();
        this.cleaned = { ...cleaned, url };
        this.useCleaned = true;
      } catch (error) {
        // A recording dropped while it was cleaned has nothing to report.
        if (run === this.#sampleRun) throw error;
      } finally {
        if (run === this.#sampleRun) this.cleaning = false;
      }
    });
  }

  #dropCleaned() {
    if (this.cleaned) URL.revokeObjectURL(this.cleaned.url);
    this.cleaned = null;
    this.useCleaned = false;
  }

  /** Resolves to true when the voice was saved. */
  create(name: string, consent: CloneConsent) {
    return this.#run(async () => {
      await api.createClone(name, consent, this.useCleaned && !!this.cleaned);
      await this.discard();
      await this.#reload();
    });
  }

  async play(id: string) {
    this.close();
    await this.#run(async () => {
      this.playing = { id, url: await api.loadClone(id) };
    });
  }

  close() {
    if (this.playing) URL.revokeObjectURL(this.playing.url);
    this.playing = null;
  }

  rename(id: string, name: string) {
    return this.#run(async () => {
      await api.renameClone(id, name);
      await this.#reload();
    });
  }

  delete(id: string) {
    if (this.playing?.id === id) this.close();
    return this.#run(async () => {
      await api.deleteClone(id);
      await this.#reload();
    });
  }

  /** After a voice is saved elsewhere, such as a designed one. */
  async reload() {
    await this.#reload();
  }

  async #reload() {
    this.voices = await api.listClones();
    await voice.refresh();
  }

  async #finish(audio: Blob | null) {
    this.recording = false;
    if (audio) await this.#run(() => this.#check(audio));
  }

  async #check(audio: Blob) {
    this.#dropCleaned();
    const sample = await api.checkSample(await decodeSample(audio));
    this.sample = { ...sample, url: await api.loadSample() };
  }

  async #run(action: () => Promise<void>) {
    this.error = null;
    this.busy = true;
    try {
      await action();
      return true;
    } catch (error) {
      this.error = toCloneError(error);
      return false;
    } finally {
      this.busy = false;
    }
  }
}

export const clones = new CloneStore();
