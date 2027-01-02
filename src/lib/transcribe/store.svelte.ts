import { isTauri } from "@tauri-apps/api/core";
import { AUTOSAVE_DELAY, CAPTURE_RATE, EXPORT_NOTICE_MS, SHOWN_LEVELS } from "#lib/constants.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import {
  addTranscript,
  familyKey,
  isActiveJob,
  isSubtitle,
  lineAt,
  Microphone,
  packFor,
  suggestedLanguage,
  toFileUrl,
  toTranscribeError,
  transcriptName,
} from "#lib/utils.js";
import { voice } from "#lib/voice/store.svelte.js";
import * as api from "./api.js";
import type {
  Caret,
  HeardText,
  LineEdit,
  OpenTranscript,
  RecordingState,
  TranscribeError,
  TranscribeSettings,
  Transcript,
  TranscriptExport,
  TranscriptLine,
} from "./types.js";

class TranscribeStore {
  /** Most recently changed first. */
  list = $state<Transcript[]>([]);
  current = $state<Transcript | null>(null);
  lines = $state<TranscriptLine[]>([]);
  error = $state<TranscribeError | null>(null);
  /** Files are held over the window. */
  dragging = $state(false);
  /** The caret's next place, until its line takes it. */
  caret = $state<Caret | null>(null);
  saveError = $state(false);
  exported = $state(false);

  // The recording from the microphone.
  recording = $state<RecordingState>("off");
  seconds = $state(0);
  /** How loud the microphone was lately, from 0 to 1. */
  levels = $state<number[]>([]);
  heard = $state({ text: "", partial: "" });
  #microphone: Microphone | null = null;
  /** Sound is sent in order, one piece after another. */
  #sending: Promise<void> = Promise.resolve();

  // The player.
  url = $state<string | null>(null);
  playing = $state(false);
  position = $state(0);
  #audio: HTMLAudioElement | null = null;

  /** Text written so far, by transcript, for jobs that run. */
  #written = $state<Record<string, string>>({});
  /** Edits that wait for a pause in typing, by line. */
  #typed = new Map<number, string>();
  #saveTimer: ReturnType<typeof setTimeout> | null = null;
  /** Edits run one after another, so each works on the lines the last one left. */
  #editing: Promise<void> = Promise.resolve();

  /** The chosen model, or one pack of the chosen family. */
  model = $derived(models.selected("transcribe"));
  /** Every language pack of the chosen model, installed or not. */
  packs = $derived(this.model ? models.variants(this.model) : []);
  /**
   * The language to write in, or empty to detect it. Until one is chosen, a model that comes in
   * language packs starts with one it has: naming the language is more reliable than detecting it.
   */
  language = $derived.by(() => {
    const chosen = preferences.transcribe.language;
    if (chosen) return packFor(this.packs, chosen) ? chosen : "";
    return this.packs.length > 1 ? suggestedLanguage(this.packs.filter(({ id }) => models.isInstalled(id))) : "";
  });
  /** What the next transcript is made with. */
  settings = $derived.by((): TranscribeSettings => {
    const chosen = preferences.transcribe;
    const whisper = this.model?.transcribe?.runtime === "whisper";
    return {
      ...chosen,
      model: this.model ? familyKey(this.model) : "",
      language: this.language,
      beam: whisper ? chosen.beam : 0,
      cpuOnly: whisper && chosen.cpuOnly,
    };
  });
  job = $derived(jobs.find(this.current?.job ?? null));
  busy = $derived(!!this.job && isActiveJob(this.job));
  written = $derived(this.current ? (this.#written[this.current.id] ?? "") : "");
  /** The line being said, while the recording plays or was stopped inside it. */
  spoken = $derived(this.position > 0 ? lineAt(this.lines, this.position * 1000) : null);
  title = $derived(this.current ? transcriptName(this.current) : "");

  async init() {
    if (!isTauri()) return;
    await api.onTranscriptChanged((transcript) => this.#changed(transcript));
    await api.onWritten(({ id, text, restart }) => {
      this.#written[id] = restart ? text : (this.#written[id] ?? "") + text;
    });
    await api.onHeard((heard) => this.#hear(heard));
    await api.onDrag((over) => (this.dragging = over));
    await this.refresh();
  }

  async refresh() {
    this.list = await api.listTranscripts().catch(() => []);
  }

  /** Opens a transcript, unless a recording is running. */
  async open(id: string) {
    if (this.recording !== "off") return;
    await this.flush();
    try {
      const transcript = await api.openTranscript(id);
      if (this.current?.id !== id) this.#unload();
      this.#show(transcript);
      await this.#loadAudio();
    } catch (error) {
      this.error = toTranscribeError(error);
      await this.refresh();
    }
  }

  /** Back to the start, ready for the next file or recording. */
  async close() {
    await this.flush();
    this.#unload();
    this.current = null;
    this.lines = [];
    this.error = null;
  }

  choose() {
    return this.#import(() => api.transcribeFile(this.settings));
  }

  /** Writes down the file that was dropped. */
  drop() {
    return this.#import(() => api.transcribeDropped(this.settings));
  }

  async #import(start: () => Promise<Transcript | null>) {
    if (this.recording !== "off" || !this.model) return;
    this.error = null;
    try {
      const transcript = await start();
      if (transcript) await this.open(transcript.id);
    } catch (error) {
      this.error = toTranscribeError(error);
    }
  }

  /** Chooses another file in place of one that couldn't be read. */
  async chooseInstead() {
    const unread = this.current?.id;
    await this.choose();
    if (unread && this.current?.id !== unread) await this.delete(unread);
  }

  /** Writes the open transcript again, with the settings chosen now. */
  async again() {
    if (!this.current || this.busy) return;
    await this.flush();
    this.error = null;
    try {
      this.#changed(await api.transcribeAgain(this.current.id, this.settings));
    } catch (error) {
      this.error = toTranscribeError(error);
    }
  }

  /** Gets the language a recording turned out to be in, then writes it down. */
  async getLanguage(pack: string) {
    const id = this.current?.id;
    if (!models.isInstalled(pack)) await models.download(pack);
    await models.settled(pack);
    if (models.isInstalled(pack) && this.current?.id === id) await this.again();
  }

  async rename(title: string) {
    if (this.current) await api.renameTranscript(this.current.id, title).catch((error) => (this.error = toTranscribeError(error)));
  }

  async delete(id: string) {
    if (this.current?.id === id) {
      this.#typed.clear();
      await this.close();
    }
    await api.deleteTranscript(id).catch((error) => (this.error = toTranscribeError(error)));
    await this.refresh();
  }

  // Editing.

  /** Keeps what is typed in a line and saves it after a short pause; an emptied line is removed once it is left. */
  type(line: number, text: string) {
    const found = this.lines.find(({ id }) => id === line);
    if (!found) return;
    found.text = text;
    this.#typed.set(line, text);
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    if (text.trim()) this.#saveTimer = setTimeout(() => void this.flush(), AUTOSAVE_DELAY);
  }

  /** Saves what was typed. */
  flush() {
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = null;
    for (const [line, text] of this.#typed) void this.#edit({ kind: "text", line, text });
    this.#typed.clear();
    return this.#editing;
  }

  /** Enter: the text after the caret goes on in a line of its own, or starts a paragraph. */
  async split(line: number, before: string, after: string) {
    this.#typed.delete(line);
    await this.flush();
    await this.#edit({ kind: "split", line, before, after }, () => 0);
  }

  /** Backspace at the start of a line: it joins the one before. */
  async merge(line: number) {
    const text = this.lines.find(({ id }) => id === line)?.text.trim() ?? "";
    if (!text) this.step(line, -1);
    await this.flush();
    if (!text) return;
    // The caret stays between the two texts.
    await this.#edit({ kind: "merge", line }, (next) => (next.id === line ? 0 : next.text.length - text.length));
  }

  /** Moves the caret into the line before or after, as the arrow keys do in one text. */
  step(line: number, by: -1 | 1) {
    const next = this.lines[this.lines.findIndex(({ id }) => id === line) + by];
    if (next) this.caret = { line: next.id, offset: by < 0 ? next.text.length : 0 };
    return !!next;
  }

  /** `place` says where the caret goes in the line to go on in; typed text leaves the page as it is. */
  #edit(edit: LineEdit, place?: (next: TranscriptLine) => number) {
    const id = this.current?.id;
    this.#editing = this.#editing.then(async () => {
      if (!id) return;
      try {
        const [transcript, next] = await api.editTranscript(id, edit);
        this.saveError = false;
        this.list = addTranscript(this.list, transcript);
        if (this.current?.id !== id) return;
        if (place || (edit.kind === "text" && !edit.text.trim())) this.#show(transcript);
        else this.current = { ...this.current, edited: true, excerpt: transcript.excerpt, words: transcript.words };
        const line = this.lines.find((found) => found.id === next);
        if (place && line) this.caret = { line: line.id, offset: place(line) };
      } catch {
        this.saveError = true;
      }
    });
    return this.#editing;
  }

  // Using the text.

  /** The whole text in paragraphs. */
  async script() {
    if (!this.current) return "";
    await this.flush();
    return api.transcriptScript(this.current.id);
  }

  /** Starts a voice project with the text as its script. */
  async send() {
    const [script, { title }] = [await this.script(), this];
    const language = this.current?.language ?? "";
    await voice.newProject();
    voice.matchLanguage(language);
    voice.script = script;
    await voice.save();
    await voice.renameProject(title);
  }

  async export(choices: TranscriptExport) {
    if (!this.current) return;
    await this.flush();
    try {
      const style = isSubtitle(choices.format) ? choices.style : "standard";
      if (!(await api.exportTranscript(this.current.id, { ...choices, style }))) return;
      this.exported = true;
      setTimeout(() => (this.exported = false), EXPORT_NOTICE_MS);
    } catch (error) {
      this.error = toTranscribeError(error);
    }
  }

  // Recording.

  async record() {
    if (this.recording !== "off" || !this.model) return;
    await this.close();
    this.recording = "starting";
    this.seconds = 0;
    this.levels = [];
    this.heard = { text: "", partial: "" };
    const microphone = new Microphone();
    try {
      await microphone.open(() => void this.stop());
      this.current = await api.startRecording(this.settings);
      this.#microphone = microphone;
      this.#sending = Promise.resolve();
      microphone.start(({ samples, level }) => {
        this.seconds += samples.byteLength / 2 / CAPTURE_RATE;
        this.levels = [...this.levels.slice(1 - SHOWN_LEVELS), level];
        this.#sending = this.#sending.then(() => api.pushRecording(samples)).catch((error) => {
          this.error = toTranscribeError(error);
          // Nothing more can be kept, such as on a full disk.
          if (this.recording !== "finishing") void this.stop();
        });
      });
      this.recording = "on";
    } catch (error) {
      microphone.close();
      this.current = null;
      this.recording = "off";
      this.error = toTranscribeError(error);
    }
  }

  pause() {
    if (!this.#microphone || (this.recording !== "on" && this.recording !== "paused")) return;
    this.#microphone.paused = this.recording === "on";
    this.recording = this.#microphone.paused ? "paused" : "on";
  }

  /** Ends the recording and opens its transcript. */
  async stop() {
    const microphone = this.#microphone;
    if (!microphone || this.recording === "finishing") return;
    this.recording = "finishing";
    await microphone.stop();
    await this.#sending;
    this.#microphone = null;
    try {
      const transcript = await api.stopRecording();
      this.recording = "off";
      if (transcript.durationMs > 0) await this.open(transcript.id);
      else await this.delete(transcript.id);
    } catch (error) {
      this.recording = "off";
      this.error = toTranscribeError(error);
    }
  }

  #hear({ id, text, partial, restart }: HeardText) {
    if (this.current?.id !== id) return;
    this.heard = { text: restart ? text : this.heard.text + text, partial };
  }

  // Listening.

  attach(audio: HTMLAudioElement | null) {
    this.#audio = audio;
  }

  toggle() {
    if (this.#audio?.paused) void this.#audio.play().catch(() => {});
    else this.#audio?.pause();
  }

  seek(seconds: number) {
    if (this.#audio && this.#audio.readyState > 0) this.#audio.currentTime = seconds;
    this.position = seconds;
  }

  /** Plays from a line's start. */
  play(line: TranscriptLine) {
    this.seek(line.startMs / 1000);
    void this.#audio?.play().catch(() => {});
  }

  async #loadAudio() {
    const { current } = this;
    if (!current || this.url || current.durationMs === 0) return;
    const path = await api.transcriptSource(current.id).catch(() => null);
    if (path && this.current?.id === current.id) this.url = toFileUrl(path, current.createdMs);
  }

  #unload() {
    this.#audio?.pause();
    this.url = null;
    this.playing = false;
    this.position = 0;
  }

  #show({ lines, ...transcript }: OpenTranscript) {
    this.current = transcript;
    this.lines = lines;
  }

  /** News from a job, a rename or the end of a recording. */
  #changed(transcript: Transcript) {
    this.list = addTranscript(this.list, transcript);
    const { current } = this;
    if (current?.id !== transcript.id) return;
    this.current = transcript;
    if (this.recording !== "off") return;
    void this.#loadAudio();
    // A finished job leaves new lines; edits made here are on the page already.
    if (!transcript.edited && transcript.updatedMs !== current.updatedMs) void this.#reload(transcript.id);
  }

  async #reload(id: string) {
    const transcript = await api.openTranscript(id).catch(() => null);
    if (transcript && this.current?.id === id) this.#show(transcript);
  }
}

export const transcribe = new TranscribeStore();
