import { SELECTION_CONTEXT_MS } from "#lib/constants.js";
import { releaseAudioUrl } from "#lib/utils.js";

/** A stretch of the Current render to play, in milliseconds. */
interface Range {
  startMs: number;
  endMs: number;
}

/** A take or version playing on its own: what it is, and where its sentence sits in it. */
interface Clip {
  owner: string;
  startMs: number;
  endMs: number;
}

/**
 * Plays the project's Current render and single sentences. Positions are in milliseconds,
 * the unit of the sentence spans from the join.
 */
class Playback {
  /** The Current render's address; null before the first render. */
  url = $state<string | null>(null);
  durationMs = $state(0);
  positionMs = $state(0);
  playing = $state(false);
  loop = $state(false);
  /** Set while a selection plays; playback stops, or loops, at its end. */
  range = $state<Range | null>(null);
  /** The sentence playing on its own, from its take. */
  sentence = $state<number | null>(null);
  clip = $state<Clip | null>(null);
  /** Where the clip is playing. */
  clipMs = $state(0);
  #audio: HTMLAudioElement | null = null;
  #single: HTMLAudioElement | null = null;
  #frame = 0;

  /** Loads a new Current render, keeping the position where it can. */
  load(url: string | null, durationMs: number) {
    const keep = this.positionMs;
    const wasPlaying = this.playing;
    this.#stopAll();
    if (this.url) releaseAudioUrl(this.url);
    this.url = url;
    this.durationMs = durationMs;
    this.#audio = url ? new Audio(url) : null;
    this.positionMs = Math.min(keep, durationMs);
    if (this.#audio) {
      this.#audio.currentTime = this.positionMs / 1000;
      this.#audio.addEventListener("ended", () => this.#ended());
      if (wasPlaying) void this.play();
    }
  }

  async play() {
    this.#stopSingle();
    if (!this.#audio) return;
    if (this.positionMs >= this.durationMs - 10) this.seek(this.range?.startMs ?? 0);
    try {
      await this.#audio.play();
      this.playing = true;
      this.#tick();
    } catch {
      this.playing = false;
    }
  }

  pause() {
    this.#audio?.pause();
    this.playing = false;
    cancelAnimationFrame(this.#frame);
  }

  toggle() {
    if (this.playing || this.sentence !== null) {
      this.pause();
      this.#stopSingle();
    } else {
      void this.play();
    }
  }

  seek(ms: number) {
    this.positionMs = Math.max(0, Math.min(ms, this.durationMs));
    if (this.#audio) this.#audio.currentTime = this.positionMs / 1000;
  }

  /** Plays a stretch with a little before and after, so it is heard in context. */
  playRange(startMs: number, endMs: number) {
    this.range = {
      startMs: Math.max(0, startMs - SELECTION_CONTEXT_MS),
      endMs: Math.min(this.durationMs, endMs + SELECTION_CONTEXT_MS),
    };
    this.seek(this.range.startMs);
    void this.play();
  }

  clearRange() {
    this.range = null;
  }

  /** Plays one sentence's own take, which may be newer than the Current render. */
  async playSentence(id: number, url: string) {
    this.pause();
    this.#stopSingle();
    const audio = new Audio(url);
    this.#single = audio;
    this.sentence = id;
    const done = () => {
      if (this.#single !== audio) return;
      this.#stopSingle();
    };
    audio.addEventListener("ended", done);
    await audio.play().catch(done);
  }

  /** Plays a take or version on its own from `fromMs`; `sentence` is highlighted meanwhile. */
  async playClip(clip: Clip & { url: string; sentence: number | null; fromMs: number }) {
    this.pause();
    this.#stopSingle();
    const audio = new Audio(clip.url);
    this.#single = audio;
    this.sentence = clip.sentence;
    this.clip = { owner: clip.owner, startMs: clip.startMs, endMs: clip.endMs };
    this.clipMs = clip.fromMs;
    audio.currentTime = clip.fromMs / 1000;
    const done = () => {
      if (this.#single === audio) this.#stopSingle();
    };
    const step = () => {
      if (this.#single !== audio) return;
      this.clipMs = audio.currentTime * 1000;
      this.#frame = requestAnimationFrame(step);
    };
    audio.addEventListener("ended", done);
    try {
      await audio.play();
      this.#frame = requestAnimationFrame(step);
    } catch {
      done();
    }
  }

  /** Stops a take or version playing on its own. */
  stopClip() {
    this.#stopSingle();
  }

  /** Stops everything playing, as when Voice Studio closes. */
  stop() {
    this.#stopAll();
  }

  unload() {
    this.#stopAll();
    if (this.url) releaseAudioUrl(this.url);
    this.url = null;
    this.durationMs = 0;
    this.positionMs = 0;
  }

  #stopSingle() {
    if (!this.#single) return;
    this.#single.pause();
    URL.revokeObjectURL(this.#single.src);
    this.#single = null;
    this.sentence = null;
    this.clip = null;
    cancelAnimationFrame(this.#frame);
  }

  #stopAll() {
    this.pause();
    this.#stopSingle();
    this.range = null;
  }

  #ended() {
    if (this.loop) {
      this.seek(this.range?.startMs ?? 0);
      void this.play();
      return;
    }
    this.pause();
    this.positionMs = this.durationMs;
  }

  #tick() {
    cancelAnimationFrame(this.#frame);
    const step = () => {
      if (!this.#audio || !this.playing) return;
      this.positionMs = this.#audio.currentTime * 1000;
      const range = this.range;
      if (range && this.positionMs >= range.endMs) {
        if (this.loop) this.seek(range.startMs);
        else {
          this.pause();
          return;
        }
      }
      this.#frame = requestAnimationFrame(step);
    };
    this.#frame = requestAnimationFrame(step);
  }
}

export const playback = new Playback();
