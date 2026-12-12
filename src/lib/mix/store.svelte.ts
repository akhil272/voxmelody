import { DEFAULT_INTRO, DEFAULT_LIFT, DEFAULT_MUSIC_VOLUME, DEFAULT_OUTRO, PREVIEW_DELAY_MS } from "#lib/constants.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import { exportRecording, loadRecording } from "#lib/library/api.js";
import type { Recording } from "#lib/library/types.js";
import type { Clip } from "#lib/takes/types.js";
import { releaseAudioUrl, toFileUrl, toMixError } from "#lib/utils.js";
import * as api from "./api.js";
import type { Lift, MixError, MixRequest, PreviewTake } from "./types.js";

/** A preview that is ready to play. */
type PreviewClip = PreviewTake & { url: string };

class MixStore {
  voiceId = $state<number | null>(null);
  musicId = $state<number | null>(null);
  volume = $state(DEFAULT_MUSIC_VOLUME);
  intro = $state(DEFAULT_INTRO);
  outro = $state(DEFAULT_OUTRO);
  duck = $state(true);
  lift = $state<Lift>(DEFAULT_LIFT);
  fit = $state(true);
  preview = $state<PreviewClip | null>(null);
  previewing = $state(false);
  previewError = $state<MixError | null>(null);
  creating = $state(false);
  clip = $state<Clip | null>(null);
  error = $state<MixError | null>(null);
  exported = $state(false);
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** Only the newest preview is shown; older ones that finish later are ignored. */
  #latest = 0;

  request(voice: Recording, music: Recording): MixRequest {
    return {
      voice: voice.id,
      music: music.id,
      volume: this.volume / 100,
      intro: this.intro,
      outro: this.outro,
      duck: this.duck,
      lift: this.lift,
      fit: this.fit,
    };
  }

  /** Mixes the preview again once the settings rest. */
  schedulePreview(request: MixRequest) {
    clearTimeout(this.#timer);
    this.#timer = setTimeout(() => void this.#renderPreview(request), PREVIEW_DELAY_MS);
  }

  async #renderPreview(request: MixRequest) {
    const ticket = ++this.#latest;
    this.previewing = true;
    try {
      const take = await api.previewMix(request);
      if (ticket !== this.#latest) return;
      this.preview = { ...take, url: toFileUrl(take.path, take.id) };
      this.previewError = null;
    } catch (error) {
      if (ticket === this.#latest) this.previewError = toMixError(error);
    } finally {
      if (ticket === this.#latest) this.previewing = false;
    }
  }

  /** Called when Mix closes. */
  endPreview() {
    clearTimeout(this.#timer);
    this.#latest++;
    this.preview = null;
    this.previewing = false;
    void api.endMixPreview();
  }

  async create(voice: Recording, music: Recording) {
    if (this.creating) return;
    this.creating = true;
    this.error = null;
    try {
      const id = await api.createMix(this.request(voice, music));
      const job = await jobs.waitFor(id);
      if (job.state === "failed") this.error = toMixError(job.error);
      if (!job.result) return;
      const clip = { ...job.result, title: voice.title, url: await loadRecording(job.result.id) };
      if (this.clip) releaseAudioUrl(this.clip.url);
      this.clip = clip;
      this.exported = false;
    } catch (error) {
      this.error = toMixError(error);
    } finally {
      this.creating = false;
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

export const mix = new MixStore();
