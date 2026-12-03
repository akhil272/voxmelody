import {
  AUTO,
  AUTO_BPM,
  AUTO_KEY,
  AUTO_LANGUAGE,
  AUTO_LENGTH,
  DEFAULT_BPM,
  DEFAULT_CREATIVITY,
  DEFAULT_GUIDANCE,
  DEFAULT_LENGTH,
  DEFAULT_SONG_LENGTH,
  MAX_LYRICS_LENGTH,
  MAX_PROMPT_LENGTH,
} from "#lib/constants.js";
import { isTauri } from "@tauri-apps/api/core";
import { estimateRender } from "#lib/jobs/api.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import { exportRecording, loadRecording } from "#lib/library/api.js";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import type { Clip } from "#lib/takes/types.js";
import { countCharacters, hasLyrics, isSeed, makesMusic, parseSeed, releaseAudioUrl, toMusicError } from "#lib/utils.js";
import * as api from "./api.js";
import type {
  LengthMode,
  MusicError,
  MusicMode,
  MusicOptions,
  MusicRequest,
  Processor,
  TempoMode,
} from "./types.js";

class MusicStore {
  mode = $state<MusicMode>("instrumental");
  prompt = $state("");
  lyrics = $state("");
  language = $state(AUTO_LANGUAGE);
  songLength = $state<LengthMode>("auto");
  songSeconds = $state(DEFAULT_SONG_LENGTH);
  seconds = $state(DEFAULT_LENGTH);
  tempo = $state<TempoMode>("auto");
  bpm = $state(DEFAULT_BPM);
  key = $state(AUTO_KEY);
  seed = $state("");
  /** Models need very different numbers of steps. */
  #customSteps = $state<Record<string, number>>({});
  guidance = $state(DEFAULT_GUIDANCE);
  creativity = $state(DEFAULT_CREATIVITY);
  processor = $state<Processor>("auto");
  /** The render shown in the studio; earlier ones keep going in the queue. */
  jobId = $state<number | null>(null);
  clip = $state<Clip | null>(null);
  /** Seconds the track should take; null before the model has run here. */
  estimate = $state<number | null>(null);
  error = $state<MusicError | null>(null);
  exported = $state(false);

  length = $derived(countCharacters(this.prompt.trim()));
  lyricsLength = $derived(countCharacters(this.lyrics.trim()));
  isSong = $derived(this.mode === "song");
  /** Only models that make the chosen type of track. */
  fits = $derived(makesMusic(this.mode));
  model = $derived(models.selected("music", this.fits));
  /** What the model follows; other controls are hidden. */
  features = $derived(this.model?.music ?? null);
  steps = $derived(this.#customSteps[this.model?.id ?? ""] ?? this.model?.music?.steps ?? AUTO);
  job = $derived(jobs.find(this.jobId));
  described = $derived(this.length > 0 && this.length <= MAX_PROMPT_LENGTH);
  ready = $derived(
    !!this.model &&
      this.described &&
      (!this.isSong || (hasLyrics(this.lyrics) && this.lyricsLength <= MAX_LYRICS_LENGTH)) &&
      (!preferences.advanced || isSeed(this.seed)),
  );

  clearError() {
    this.error = null;
  }

  setSteps(steps: number) {
    if (this.model) this.#customSteps[this.model.id] = steps;
  }

  /** Hidden controls never change the result. */
  #options(): MusicOptions {
    const { advanced } = preferences;
    const features = this.features;
    return {
      seed: advanced ? parseSeed(this.seed) : null,
      steps: advanced && features?.steps ? this.steps : AUTO,
      guidance: advanced && features?.guidance ? this.guidance : AUTO,
      creativity: advanced && features?.creativity ? this.creativity : AUTO,
      cpuOnly: advanced && this.processor === "cpu",
    };
  }

  #seconds() {
    if (!this.isSong) return this.seconds;
    return this.songLength === "custom" ? this.songSeconds : AUTO_LENGTH;
  }

  #song() {
    if (!this.isSong) return null;
    const auto = !this.features?.language || this.language === AUTO_LANGUAGE;
    return { lyrics: this.lyrics.trim(), language: auto ? "" : this.language };
  }

  /** The request for the track as it stands. */
  #request(): MusicRequest | null {
    const { model } = this;
    if (!this.ready || !model) return null;
    return {
      model: model.id,
      prompt: this.prompt.trim(),
      seconds: this.#seconds(),
      song: this.#song(),
      bpm: this.features?.tempo && this.tempo === "custom" ? this.bpm : AUTO_BPM,
      key: this.features?.tempo && this.key !== AUTO_KEY ? this.key : "",
      options: this.#options(),
    };
  }

  async refreshEstimate() {
    const request = this.#request();
    this.estimate = request && isTauri() ? await estimateRender("music", request).catch(() => null) : null;
  }

  async generate() {
    const request = this.#request();
    if (!request) return;
    this.error = null;
    try {
      const id = await api.compose(request);
      this.jobId = id;
      const job = await jobs.waitFor(id);
      // A newer track has taken the studio's place.
      if (job.id !== this.jobId) return;
      if (job.state === "failed") this.error = toMusicError(job.error);
      if (!job.result) return;
      const clip = { ...job.result, title: job.title, url: await loadRecording(job.result.id) };
      if (this.clip) releaseAudioUrl(this.clip.url);
      this.clip = clip;
      this.exported = false;
    } catch (error) {
      const code = toMusicError(error);
      this.error = code === "cancelled" ? null : code;
    }
  }

  /** Drops a clip that was deleted from the library. */
  forget(id: number) {
    if (this.clip?.id !== id) return;
    releaseAudioUrl(this.clip.url);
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
}

export const music = new MusicStore();
