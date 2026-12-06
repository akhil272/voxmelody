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
  MAX_MUSIC_TAKES,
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
  /** Tracks made here, newest first; the player holds one of them. */
  takes = $state<(Clip & { number: number })[]>([]);
  /** Takes are numbered as they arrive, so a number keeps naming the same track after older ones drop off. */
  #made = 0;
  /** The next example brief Try an example adds. */
  #example = 0;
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

  /** Whether any advanced control is away from its default. */
  customised = $derived(
    this.tempo !== "auto" ||
      this.key !== AUTO_KEY ||
      this.language !== AUTO_LANGUAGE ||
      this.seed.trim() !== "" ||
      this.guidance !== DEFAULT_GUIDANCE ||
      this.creativity !== DEFAULT_CREATIVITY ||
      this.processor !== "auto" ||
      Object.keys(this.#customSteps).length > 0,
  );

  /** Puts every advanced control back to its default. */
  resetAdvanced() {
    this.tempo = "auto";
    this.bpm = DEFAULT_BPM;
    this.key = AUTO_KEY;
    this.language = AUTO_LANGUAGE;
    this.seed = "";
    this.#customSteps = {};
    this.guidance = DEFAULT_GUIDANCE;
    this.creativity = DEFAULT_CREATIVITY;
    this.processor = "auto";
  }

  /** Closing Advanced controls only hides them: what was set still shapes the track until it is reset. */
  #options(): MusicOptions {
    const features = this.features;
    return {
      seed: parseSeed(this.seed),
      steps: features?.steps ? this.steps : AUTO,
      guidance: features?.guidance ? this.guidance : AUTO,
      creativity: features?.creativity ? this.creativity : AUTO,
      cpuOnly: this.processor === "cpu",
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
      this.#made += 1;
      const clip = { ...job.result, title: job.title, url: await loadRecording(job.result.id), number: this.#made };
      const kept = [clip, ...this.takes];
      for (const old of kept.slice(MAX_MUSIC_TAKES)) releaseAudioUrl(old.url);
      this.takes = kept.slice(0, MAX_MUSIC_TAKES);
      this.clip = clip;
      this.exported = false;
    } catch (error) {
      const code = toMusicError(error);
      this.error = code === "cancelled" ? null : code;
    }
  }

  /** Drops a clip that was deleted from the library. */
  forget(id: number) {
    const gone = this.takes.find((take) => take.id === id);
    if (!gone) return;
    releaseAudioUrl(gone.url);
    this.takes = this.takes.filter((take) => take.id !== id);
    if (this.clip?.id === id) this.clip = this.takes[0] ?? null;
  }

  /** Loads an earlier take in the player. */
  choose(take: Clip) {
    this.clip = take;
    this.exported = false;
  }

  /** Adds an editable example to the brief, for when the words for a sound are hard to find. */
  addExample(examples: readonly string[]) {
    const example = examples[this.#example % examples.length];
    this.#example += 1;
    this.prompt = this.prompt.trim() ? `${this.prompt.trimEnd()} ${example}` : example;
    this.error = null;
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
