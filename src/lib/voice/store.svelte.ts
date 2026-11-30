import { isTauri } from "@tauri-apps/api/core";
import { AUTO, DEFAULT_PAUSE, DEFAULT_SPEED, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
import { estimateRender } from "#lib/jobs/api.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import type { Job } from "#lib/jobs/types.js";
import { exportRecording, loadRecording } from "#lib/library/api.js";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import { loadTake } from "#lib/takes/api.js";
import type { Clip } from "#lib/takes/types.js";
import { closestVoice, countCharacters, toVoiceError } from "#lib/utils.js";
import * as api from "./api.js";
import type { SpeechRequest, Voice, VoiceError } from "./types.js";

class VoiceStore {
  voices = $state<Voice[]>([]);
  choice = $state<Voice | null>(null);
  script = $state("");
  speed = $state(DEFAULT_SPEED);
  pause = $state(DEFAULT_PAUSE);
  threads = $state(AUTO);
  steps = $state(AUTO);
  /** The render shown in the studio; earlier ones keep going in the queue. */
  jobId = $state<number | null>(null);
  previewId = $state<number | null>(null);
  previewing = $state(false);
  /** Seconds the script should take; null before the voice has run here. */
  estimate = $state<number | null>(null);
  clip = $state<Clip | null>(null);
  error = $state<VoiceError | null>(null);
  exported = $state(false);
  #preview: HTMLAudioElement | null = null;

  available = $derived(this.voices.filter(({ model }) => model === models.selected("voice")?.id));
  voice = $derived(closestVoice(this.available, this.choice));
  length = $derived(countCharacters(this.script));
  ready = $derived(!!this.voice && this.script.trim() !== "" && this.length <= MAX_SCRIPT_LENGTH);
  job = $derived(jobs.find(this.jobId));

  async init() {
    if (!isTauri()) return;
    await this.refresh();
  }

  async refresh() {
    this.voices = await api.listVoices();
  }

  /** Selects a cloned voice and its model. False when the model is not installed. */
  useClone(id: string) {
    const model = models.cloning;
    if (!model || !models.isInstalled(model.id)) return false;
    preferences.setModel("voice", model.id);
    this.setVoice(id);
    return true;
  }

  setVoice(id: string) {
    this.choice = this.available.find((voice) => voice.id === id) ?? null;
  }

  clearError() {
    this.error = null;
  }

  setLanguage(language: string) {
    const speaking = this.available.filter((voice) => voice.language === language);
    this.choice = speaking.find(({ name }) => name === this.voice?.name) ?? speaking[0] ?? null;
  }

  async playPreview() {
    if (this.previewing) return;
    const job = await this.#speak(true);
    if (!job?.result) return;
    this.#preview = new Audio(await loadTake(job.result.id));
    // Rejects when another request stops the preview before it starts.
    await this.#preview.play().catch(() => undefined);
  }

  async generate() {
    const job = await this.#speak(false);
    // A newer render has taken the studio's place.
    if (!job?.result || job.id !== this.jobId) return;
    const clip = { ...job.result, title: job.title, url: await loadRecording(job.result.id) };
    if (this.clip) URL.revokeObjectURL(this.clip.url);
    this.clip = clip;
    this.exported = false;
  }

  async cancelPreview() {
    if (this.previewId !== null) await jobs.cancel(this.previewId);
  }

  /** Drops a clip that was deleted from the library. */
  forget(id: number) {
    if (this.clip?.id !== id) return;
    URL.revokeObjectURL(this.clip.url);
    this.clip = null;
  }

  async export() {
    if (!this.clip) return;
    this.error = null;
    try {
      this.exported = await exportRecording(this.clip.id, this.clip.title);
    } catch {
      this.error = "output";
    }
  }

  #stopPreview() {
    if (!this.#preview) return;
    this.#preview.pause();
    URL.revokeObjectURL(this.#preview.src);
    this.#preview = null;
  }

  /** The request for the script as it stands. Hidden controls never change the result. */
  #request(preview: boolean): SpeechRequest | null {
    const { voice } = this;
    if (!this.ready || !voice) return null;
    const { advanced } = preferences;
    return {
      text: this.script,
      model: voice.model,
      voice: voice.id,
      speed: this.speed,
      preview,
      pause: advanced ? this.pause : DEFAULT_PAUSE,
      threads: advanced ? this.threads : AUTO,
      steps: advanced ? this.steps : AUTO,
    };
  }

  async refreshEstimate() {
    const request = this.#request(false);
    this.estimate = request && isTauri() ? await estimateRender("speech", request).catch(() => null) : null;
  }

  /** Queues the script and waits for it; null when it did not finish. */
  async #speak(preview: boolean): Promise<Job | null> {
    const request = this.#request(preview);
    if (!request) return null;
    this.#stopPreview();
    this.error = null;
    if (preview) this.previewing = true;
    try {
      const id = await api.speak(request);
      if (preview) this.previewId = id;
      else this.jobId = id;
      const job = await jobs.waitFor(id);
      if (job.state === "failed" && (preview || job.id === this.jobId)) this.error = toVoiceError(job.error);
      return job.state === "finished" ? job : null;
    } catch (error) {
      const code = toVoiceError(error);
      this.error = code === "cancelled" ? null : code;
      return null;
    } finally {
      if (preview) {
        this.previewing = false;
        this.previewId = null;
      }
    }
  }
}

export const voice = new VoiceStore();
