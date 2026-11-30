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
import { closestVoice, countCharacters, modelName, sampleText, toVoiceError, voiceKey } from "#lib/utils.js";
import * as api from "./api.js";
import type { SampleKey, SpeechRequest, Voice, VoiceChoice, VoiceError } from "./types.js";

/** The sample being prepared or played. */
interface Sample {
  key: string;
  playing: boolean;
}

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
  sample = $state<Sample | null>(null);
  #preview: HTMLAudioElement | null = null;
  #sampleAudio: HTMLAudioElement | null = null;
  #sampleJob: number | null = null;
  #sampleToken = 0;

  available = $derived(this.voices.filter(({ model }) => model === models.selected("voice")?.id));
  voice = $derived(closestVoice(this.available, this.choice));
  length = $derived(countCharacters(this.script));
  ready = $derived(!!this.voice && this.script.trim() !== "" && this.length <= MAX_SCRIPT_LENGTH);
  job = $derived(jobs.find(this.jobId));
  /** What keeps Generate from running, if anything. */
  needs = $derived(!this.voice ? ("voice" as const) : this.script.trim() === "" ? ("script" as const) : null);

  /** Every voice of the installed models, one size per family, as the picker lists them. */
  choices = $derived.by((): VoiceChoice[] => {
    const installed = new Map(models.installedFamilies("voice").map((model) => [model.id, model]));
    return this.voices.flatMap((voice) => {
      const model = installed.get(voice.model);
      if (!model) return [];
      const cloned = model.id === models.cloning?.id;
      return [{ voice, key: voiceKey(model, voice), modelName: modelName(model), cloned }];
    });
  });
  /** The chosen voice as the picker shows it. */
  current = $derived(this.choices.find(({ voice }) => voice.id === this.voice?.id && voice.model === this.voice.model));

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

  /** Chooses a voice and the model that speaks it. */
  choose({ voice, key }: VoiceChoice) {
    preferences.setModel("voice", voice.model);
    this.choice = voice;
    preferences.useVoice(key);
    this.clearError();
  }

  /** Plays a voice's sample, or stops it when it is already playing. */
  async toggleSample(choice: VoiceChoice) {
    const same = this.sample?.key === choice.key;
    await this.stopSample();
    if (same) return;
    // State is proxied, so a counter tells whether this sample is still the current one.
    const token = ++this.#sampleToken;
    this.sample = { key: choice.key, playing: false };
    const url = await this.#loadSample(choice);
    if (token !== this.#sampleToken || !url) {
      if (url) URL.revokeObjectURL(url);
      if (token === this.#sampleToken) this.sample = null;
      return;
    }
    const audio = new Audio(url);
    this.#sampleAudio = audio;
    this.sample = { key: choice.key, playing: true };
    const done = () => {
      if (this.#sampleAudio !== audio) return;
      this.#sampleAudio = null;
      URL.revokeObjectURL(url);
      this.sample = null;
    };
    audio.addEventListener("ended", done);
    await audio.play().catch(done);
  }

  async stopSample() {
    this.#sampleToken++;
    const job = this.#sampleJob;
    this.#sampleJob = null;
    this.sample = null;
    if (this.#sampleAudio) {
      this.#sampleAudio.pause();
      URL.revokeObjectURL(this.#sampleAudio.src);
      this.#sampleAudio = null;
    }
    if (job !== null) await jobs.cancel(job);
  }

  /** A cached sample, or one rendered now through the queue ahead of other renders. */
  async #loadSample({ voice, cloned }: VoiceChoice): Promise<string | null> {
    // Cloned voices keep their own pace.
    const speed = cloned ? DEFAULT_SPEED : this.speed;
    const key: SampleKey = { model: voice.model, voice: voice.id, speed, text: sampleText(voice.language) };
    const cached = await api.readSample(key).catch(() => null);
    if (cached) return cached;
    const request: SpeechRequest = {
      ...key,
      preview: false,
      sample: true,
      pause: DEFAULT_PAUSE,
      threads: AUTO,
      steps: AUTO,
    };
    try {
      const id = await api.speak(request);
      this.#sampleJob = id;
      const job = await jobs.waitFor(id);
      if (this.#sampleJob === id) this.#sampleJob = null;
      if (job.state === "failed") this.error = toVoiceError(job.error);
      return job.state === "finished" && job.result ? await loadTake(job.result.id) : null;
    } catch (error) {
      const code = toVoiceError(error);
      this.error = code === "cancelled" ? null : code;
      return null;
    }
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
