import { toLibraryError } from "#lib/utils.js";
import * as api from "./api.js";
import type { LibraryError, Recording } from "./types.js";

/** The Library's one player: the recording chosen from the list. */
class LibraryPlayer {
  /** The chosen recording; null shows the newest. */
  selectedId = $state<number | null>(null);
  url = $state<string | null>(null);
  playing = $state(false);
  position = $state(0);
  error = $state<LibraryError | null>(null);

  #audio: HTMLAudioElement | null = null;
  /** The recording that is loaded, and its version, so a new render of a project loads again. */
  #id: number | null = null;
  #version = "";
  /** The recording to play as soon as it loads. */
  #wanted: number | null = null;

  attach(audio: HTMLAudioElement | null) {
    if (!audio) this.#unload();
    this.#audio = audio;
  }

  /** Plays or pauses a recording, selecting it first. */
  toggle(id: number) {
    this.selectedId = id;
    if (this.#id !== id || !this.url || !this.#audio?.readyState) {
      this.#wanted = id;
    } else if (this.#audio.paused) {
      void this.#audio.play().catch(() => {});
    } else {
      this.#audio.pause();
    }
  }

  /** Follows the recording on the desk; one that was playing carries on with the next. */
  async load(recording: Recording | undefined) {
    const version = recording ? [recording.id, recording.createdMs, recording.available].join(":") : "";
    if (version === this.#version) return;
    if (this.playing && recording) this.#wanted = recording.id;
    this.#unload();
    this.error = null;
    if (!recording) return;
    this.#id = recording.id;
    this.#version = version;
    if (!recording.available) return;
    try {
      const url = await api.loadRecording(recording.id);
      if (this.#version === version) this.url = url;
    } catch (error) {
      if (this.#version === version) this.error = toLibraryError(error);
    }
  }

  /** The audio is ready. */
  ready() {
    if (this.#wanted === this.#id) void this.#audio?.play().catch(() => {});
    this.#wanted = null;
  }

  seek(seconds: number) {
    if (this.#audio && this.#audio.readyState > 0) this.#audio.currentTime = seconds;
    this.position = seconds;
  }

  /** Lets go of files that are about to be deleted. */
  release(ids: number[]) {
    if (this.#id !== null && ids.includes(this.#id)) this.#unload();
    if (this.selectedId !== null && ids.includes(this.selectedId)) this.selectedId = null;
  }

  #unload() {
    if (this.#audio?.currentSrc) {
      this.#audio.pause();
      this.#audio.removeAttribute("src");
      this.#audio.load();
    }
    this.#id = null;
    this.#version = "";
    this.url = null;
    this.playing = false;
    this.position = 0;
  }
}

export const player = new LibraryPlayer();
