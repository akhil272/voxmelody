import {
  AUTO,
  AUTO_BPM,
  AUTO_KEY,
  AUTO_LANGUAGE,
  AUTO_LENGTH,
  AUTOSAVE_DELAY,
  COPY,
  CUSTOM_LENGTH,
  DEFAULT_CREATIVITY,
  DEFAULT_GUIDANCE,
  FIT_LYRICS,
  MAX_LYRICS_LENGTH,
  MAX_PROMPT_LENGTH,
  RESTORE_MS,
} from "#lib/constants.js";
import { isTauri } from "@tauri-apps/api/core";
import { estimateRender } from "#lib/jobs/api.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import { exportRecording, loadRecording } from "#lib/library/api.js";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import {
  countCharacters,
  defaultDraft,
  hasLyrics,
  isSeed,
  makesMusic,
  musicGuide,
  parseSeed,
  parseTempo,
  randomSeed,
  recipeToDraft,
  releaseAudioUrl,
  takeName,
  takesBytes,
  toDraft,
  toMusicError,
} from "#lib/utils.js";
import * as api from "./api.js";
import type {
  MusicDraft,
  MusicError,
  MusicExample,
  MusicMode,
  MusicOptions,
  MusicReason,
  MusicRequest,
  MusicSession,
  MusicTake,
  Processor,
} from "./types.js";

export type CompareSide = "a" | "b";

class MusicStore {
  /** The session the composer and player belong to. */
  session = $state<MusicSession | null>(null);
  saved = $state(false);
  saveError = $state(false);

  // The draft, saved with the session as the person writes.
  mode = $state<MusicMode>("instrumental");
  prompt = $state("");
  lyrics = $state("");
  language = $state(AUTO_LANGUAGE);
  length = $state("30");
  seconds = $state(30);
  songLength = $state(FIT_LYRICS);
  songSeconds = $state(60);
  bpm = $state("");
  key = $state(AUTO_KEY);
  seed = $state("");
  /** Models need very different numbers of steps. */
  #customSteps = $state<Record<string, number>>({});
  guidance = $state(DEFAULT_GUIDANCE);
  creativity = $state(DEFAULT_CREATIVITY);
  processor = $state<Processor>("auto");

  /** What an example replaced, offered back for a moment. */
  restorable = $state<{ prompt: string; lyrics: string; bpm: string } | null>(null);
  #restoreTimer: ReturnType<typeof setTimeout> | null = null;

  /** Each session's latest render, so switching sessions never shows or cancels another's. */
  #jobIds = $state<Record<string, number>>({});
  error = $state<MusicError | null>(null);
  /** Seconds the track should take; null before the model has run here. */
  estimate = $state<number | null>(null);
  /** The take whose export finished last. */
  exported = $state<number | null>(null);

  // The player.
  selected = $state<number | null>(null);
  /** Where the transport should start a newly loaded take, to compare at the same moment. */
  startAt = $state(0);
  /** Whether a newly loaded take starts playing. */
  resume = $state(false);
  url = $state<string | null>(null);
  playing = $state(false);
  position = $state(0);
  compare = $state<{ a: number; b: number } | null>(null);
  takesOpen = $state(false);

  #urls = new Map<number, string>();
  #opening: Promise<void> | null = null;
  #saveTimer: ReturnType<typeof setTimeout> | null = null;
  #lastSaved = "";
  /** The newest take number seen, so a finished take is shown once. */
  #seen = 0;

  promptLength = $derived(countCharacters(this.prompt.trim()));
  lyricsLength = $derived(countCharacters(this.lyrics.trim()));
  isSong = $derived(this.mode === "song");
  /** Only models that make the chosen type of track. */
  fits = $derived(makesMusic(this.mode));
  model = $derived(models.selected("music", this.fits));
  /** What the model follows; other controls are hidden. */
  features = $derived(this.model?.music ?? null);
  /** Examples and a tip written for the chosen model, since each likes to be described differently. */
  guide = $derived(COPY.music.guides[musicGuide(this.model?.id)]);
  starters = $derived<readonly MusicExample[]>(this.guide.starters[this.mode]);
  steps = $derived(this.#customSteps[this.model?.id ?? ""] ?? this.model?.music?.steps ?? AUTO);
  job = $derived(jobs.find(this.session ? (this.#jobIds[this.session.id] ?? null) : null));
  described = $derived(this.promptLength > 0 && this.promptLength <= MAX_PROMPT_LENGTH);
  /** The track's length in seconds; zero fits a song to its lyrics. */
  trackSeconds = $derived.by(() => {
    if (!this.isSong) return this.length === CUSTOM_LENGTH ? this.seconds : Number(this.length);
    if (this.songLength === FIT_LYRICS) return AUTO_LENGTH;
    return this.songLength === CUSTOM_LENGTH ? this.songSeconds : Number(this.songLength);
  });
  tempo = $derived(parseTempo(this.bpm));
  title = $derived(this.session?.name || COPY.music.session.untitled);
  takes = $derived(this.session?.takes ?? []);
  maxTakes = $derived(this.session?.maxTakes ?? 0);
  bytes = $derived(takesBytes(this.takes));
  take = $derived(this.takes.find((take) => take.number === this.selected) ?? null);
  /** The take a new one replaces when the session is full: the oldest that is not kept. */
  makesRoom = $derived(
    this.session && this.takes.length >= this.maxTakes ? (this.takes.findLast((take) => !take.kept) ?? null) : null,
  );
  full = $derived(!!this.session && this.takes.length >= this.maxTakes && !this.makesRoom);

  /** Why Generate waits, if it does. */
  reason = $derived.by((): MusicReason | null => {
    if (this.promptLength === 0) return "describe";
    if (this.promptLength > MAX_PROMPT_LENGTH) return "promptLength";
    if (this.isSong && !hasLyrics(this.lyrics)) return "lyrics";
    if (this.isSong && this.lyricsLength > MAX_LYRICS_LENGTH) return "lyricsLength";
    if (this.features?.tempo && this.tempo === null) return "tempo";
    if (preferences.advanced && !isSeed(this.seed)) return "seed";
    if (this.full) return "full";
    return null;
  });
  ready = $derived(!!this.model && !!this.session && !this.reason);

  /** Whether any advanced control is away from its default. */
  customised = $derived(
    this.seed.trim() !== "" ||
      this.guidance !== DEFAULT_GUIDANCE ||
      this.creativity !== DEFAULT_CREATIVITY ||
      this.processor !== "auto" ||
      Object.keys(this.#customSteps).length > 0,
  );

  /** The draft as it is saved, to tell when it changed. */
  snapshot = $derived(JSON.stringify(this.#draft()));

  /** Opens the current session once; later calls wait for the same opening. */
  open() {
    this.#opening ??= this.#open(null).catch(() => {
      this.#opening = null;
    });
    return this.#opening;
  }

  async #open(id: string | null) {
    const typed = this.prompt;
    const session = await api.openSession(id);
    this.#show(session);
    // Words typed on Home before the studio opened belong to this session.
    if (typed.trim() && !session.draft?.prompt) this.prompt = typed;
    void this.#listen();
  }

  #listening = false;
  async #listen() {
    if (this.#listening || !isTauri()) return;
    this.#listening = true;
    await api.onSessionChanged((id) => {
      if (id === this.session?.id) void this.refresh();
    });
  }

  /** Shows a session: its draft in the composer and its newest take in the player. */
  #show(session: MusicSession) {
    this.#apply(toDraft(session.draft));
    this.session = session;
    this.#lastSaved = this.snapshot;
    this.saved = true;
    this.saveError = false;
    this.error = null;
    this.compare = null;
    this.takesOpen = false;
    this.#seen = Math.max(0, ...session.takes.map((take) => take.number));
    this.#releaseUrls();
    void this.select(session.takes[0]?.number ?? null);
  }

  /** Picks up takes that finished, without taking the player from what is playing. */
  async refresh() {
    if (!this.session) return;
    const session = await api.openSession(this.session.id).catch(() => null);
    if (!session || session.id !== this.session.id) return;
    // The draft stays as typed; only what rendering changed is taken.
    const { takes, name, named, nextTake, updatedMs } = session;
    this.session = { ...this.session, takes, name, named, nextTake, updatedMs };
    this.#drop();
    const newest = session.takes[0];
    if (newest && newest.number > this.#seen) {
      this.#seen = newest.number;
      if (!this.playing) void this.select(newest.number);
    }
  }

  /** A recording deleted in the Library leaves its session too. */
  forget(id: number) {
    if (this.takes.some((take) => take.recording.id === id)) void this.refresh();
  }

  /** Forgets player state for takes that are gone. */
  #drop() {
    const numbers = new Set(this.takes.map((take) => take.number));
    if (this.selected !== null && !numbers.has(this.selected)) void this.select(this.takes[0]?.number ?? null);
    if (this.compare && !(numbers.has(this.compare.a) && numbers.has(this.compare.b))) this.compare = null;
    if (this.takes.length < 2) this.compare = null;
    if (this.takes.length === 0) this.takesOpen = false;
  }

  #apply(draft: MusicDraft) {
    this.mode = draft.mode;
    this.prompt = draft.prompt;
    this.lyrics = draft.lyrics;
    this.language = draft.language;
    this.length = draft.length;
    this.seconds = draft.seconds;
    this.songLength = draft.songLength;
    this.songSeconds = draft.songSeconds;
    this.bpm = draft.bpm;
    this.key = draft.key;
    this.seed = draft.seed;
    this.#customSteps = { ...draft.steps };
    this.guidance = draft.guidance;
    this.creativity = draft.creativity;
    this.processor = draft.processor;
    // The session's model, when it is installed and makes this type of track.
    const fits = makesMusic(draft.mode);
    if (draft.model && models.installed("music", fits).some((model) => model.id === draft.model)) {
      preferences.setModel("music", draft.model);
    }
  }

  #draft(): MusicDraft {
    return {
      mode: this.mode,
      model: this.model?.id ?? "",
      prompt: this.prompt,
      lyrics: this.lyrics,
      language: this.language,
      length: this.length,
      seconds: this.seconds,
      songLength: this.songLength,
      songSeconds: this.songSeconds,
      bpm: this.bpm,
      key: this.key,
      seed: this.seed,
      steps: { ...this.#customSteps },
      guidance: this.guidance,
      creativity: this.creativity,
      processor: this.processor,
    };
  }

  /** Saves after a short pause in typing. */
  scheduleSave() {
    if (!this.session || this.snapshot === this.#lastSaved) return;
    this.saved = false;
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => void this.save(), AUTOSAVE_DELAY);
  }

  async save() {
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = null;
    const session = this.session;
    const snapshot = this.snapshot;
    if (!session || snapshot === this.#lastSaved) return;
    try {
      await api.saveDraft(session.id, this.#draft());
      this.#lastSaved = snapshot;
      this.saved = true;
      this.saveError = false;
    } catch {
      this.saveError = true;
    }
  }

  clearError() {
    this.error = null;
  }

  setSteps(steps: number) {
    if (this.model) this.#customSteps = { ...this.#customSteps, [this.model.id]: steps };
  }

  /** Puts every advanced control back to its default. */
  resetAdvanced() {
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
      // A random seed is drawn here, so the take's settings can make it again.
      seed: parseSeed(this.seed) ?? randomSeed(),
      steps: features?.steps ? this.steps : AUTO,
      guidance: features?.guidance ? this.guidance : AUTO,
      creativity: features?.creativity ? this.creativity : AUTO,
      cpuOnly: this.processor === "cpu",
    };
  }

  #song() {
    if (!this.isSong) return null;
    const auto = !this.features?.language || this.language === AUTO_LANGUAGE;
    return { lyrics: this.lyrics.trim(), language: auto ? "" : this.language };
  }

  /** The request for the track as it stands. */
  #request(): MusicRequest | null {
    const { model, session } = this;
    if (!this.ready || !model || !session) return null;
    return {
      model: model.id,
      prompt: this.prompt.trim(),
      seconds: this.trackSeconds,
      song: this.#song(),
      bpm: this.features?.tempo ? (this.tempo ?? AUTO_BPM) : AUTO_BPM,
      key: this.features?.tempo && this.key !== AUTO_KEY ? this.key : "",
      options: this.#options(),
      session: session.id,
    };
  }

  async refreshEstimate() {
    const request = this.#request();
    this.estimate = request && isTauri() ? await estimateRender("music", request).catch(() => null) : null;
  }

  async generate() {
    await this.open();
    const request = this.#request();
    const session = this.session;
    if (!request || !session) return;
    this.error = null;
    void this.save();
    try {
      const id = await api.compose(request);
      this.#jobIds = { ...this.#jobIds, [session.id]: id };
      const job = await jobs.waitFor(id);
      // Only the session that asked shows the outcome; its take is filed either way.
      if (this.session?.id !== session.id || this.#jobIds[session.id] !== id) return;
      if (job.state === "failed") this.error = toMusicError(job.error);
      if (job.result) await this.refresh();
    } catch (error) {
      const code = toMusicError(error);
      if (this.session?.id === session.id) this.error = code === "cancelled" ? null : code;
    }
  }

  /** The player's audio, so choosing the take already loaded can still start it. */
  #audio: HTMLAudioElement | null = null;
  attach(audio: HTMLAudioElement | null) {
    this.#audio = audio;
  }

  /**
   * Loads a take in the player. `align` keeps the playhead and playing state, to compare
   * at the same moment; `play` starts it.
   */
  async select(number: number | null, align = false, play = false) {
    const take = this.takes.find((item) => item.number === number) ?? null;
    if (take && take.number === this.selected && this.url) {
      if (play) void this.#audio?.play().catch(() => {});
      return;
    }
    this.startAt = align ? this.position : 0;
    this.resume = play || (align && this.playing);
    this.selected = take?.number ?? null;
    this.exported = null;
    if (!take) {
      this.url = null;
      return;
    }
    const id = take.recording.id;
    let url = this.#urls.get(id);
    if (!url) {
      url = await loadRecording(id).catch(() => "");
      if (url) this.#urls.set(id, url);
    }
    // A later choice may have replaced this one while it loaded.
    if (this.selected === take.number) this.url = url || null;
  }

  #releaseUrls() {
    for (const url of this.#urls.values()) releaseAudioUrl(url);
    this.#urls.clear();
    this.url = null;
  }

  startCompare() {
    if (this.takes.length < 2) return;
    const a = this.selected ?? this.takes[0].number;
    const b = this.takes.find((take) => take.number !== a)?.number ?? a;
    this.compare = { a, b };
  }

  setCompare(side: CompareSide, number: number) {
    if (!this.compare) return;
    this.compare = { ...this.compare, [side]: number };
    if (this.side === side) void this.select(number, true);
  }

  /** Which side of the comparison is in the player. */
  side = $derived.by((): CompareSide | null => {
    if (!this.compare) return null;
    if (this.selected === this.compare.a) return "a";
    return this.selected === this.compare.b ? "b" : null;
  });

  /** Takes a side of the comparison can load: never the other side's, so A and B always differ. */
  compareOptions(side: CompareSide) {
    const other = this.compare?.[side === "a" ? "b" : "a"];
    return this.takes
      .filter((take) => take.number !== other)
      .map((take) => ({ value: String(take.number), label: takeName(take.number) }));
  }

  hear(side: CompareSide) {
    if (this.compare) void this.select(this.compare[side], true);
  }

  async keep(take: MusicTake, kept = !take.kept) {
    const session = this.session;
    if (!session) return;
    try {
      await api.keepTake(session.id, take.number, kept);
      if (this.session?.id !== session.id) return;
      this.session = {
        ...session,
        takes: session.takes.map((item) => (item.number === take.number ? { ...item, kept } : item)),
      };
    } catch (error) {
      this.error = toMusicError(error);
    }
  }

  /** Removes takes and deletes their audio. */
  async remove(numbers: number[]) {
    const session = this.session;
    if (!session || numbers.length === 0) return;
    try {
      const next = await api.removeTakes(session.id, numbers);
      if (this.session?.id !== session.id) return;
      for (const take of session.takes.filter((item) => numbers.includes(item.number))) {
        const url = this.#urls.get(take.recording.id);
        if (url) releaseAudioUrl(url);
        this.#urls.delete(take.recording.id);
      }
      this.session = { ...this.session, takes: next.takes, nextTake: next.nextTake };
      this.#drop();
    } catch (error) {
      this.error = toMusicError(error);
    }
  }

  /** Removes every take that is not kept. */
  clearTakes() {
    return this.remove(this.takes.filter((take) => !take.kept).map((take) => take.number));
  }

  async newSession(draft: MusicDraft = defaultDraft(this.model?.id ?? "", this.mode), name = "") {
    await this.save();
    try {
      this.#show(await api.createSession(name, draft));
    } catch (error) {
      this.error = toMusicError(error);
    }
  }

  async openSession(id: string) {
    if (id === this.session?.id) return;
    await this.save();
    try {
      this.#show(await api.openSession(id));
    } catch (error) {
      this.error = toMusicError(error);
    }
  }

  async rename(name: string) {
    const session = this.session;
    if (!session) return;
    try {
      await api.renameSession(session.id, name);
      if (this.session?.id === session.id) this.session = { ...session, name: name.trim(), named: true };
    } catch (error) {
      this.error = toMusicError(error);
    }
  }

  /** Deletes this session and opens the latest other one, or a new one. */
  async deleteSession() {
    const session = this.session;
    if (!session) return;
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = null;
    try {
      await api.deleteSession(session.id);
      this.#show(await api.openSession(null));
    } catch (error) {
      this.error = toMusicError(error);
    }
  }

  /** Puts a take's settings in the composer, or in a new session. */
  async reuse(take: MusicTake, fresh: boolean) {
    const draft = recipeToDraft(take.recipe, this.#draft());
    if (fresh) {
      await this.newSession(draft, COPY.music.session.variation(this.title));
      return;
    }
    this.#apply(draft);
  }

  /** Starts the description from an example; the words it replaced can be restored for a moment. */
  useExample(example: MusicExample) {
    this.restorable = { prompt: this.prompt, lyrics: this.lyrics, bpm: this.bpm };
    this.prompt = example.prompt;
    if (example.lyrics && !hasLyrics(this.lyrics)) this.lyrics = example.lyrics;
    if (example.bpm && this.features?.tempo) this.bpm = String(example.bpm);
    this.error = null;
    if (this.#restoreTimer) clearTimeout(this.#restoreTimer);
    this.#restoreTimer = setTimeout(() => (this.restorable = null), RESTORE_MS);
    // Nothing to restore over an empty draft.
    if (!this.restorable.prompt.trim() && !this.restorable.lyrics.trim()) this.restorable = null;
  }

  restore() {
    if (!this.restorable) return;
    ({ prompt: this.prompt, lyrics: this.lyrics, bpm: this.bpm } = this.restorable);
    this.restorable = null;
  }

  async export(take: MusicTake | null = this.take) {
    if (!take) return;
    this.error = null;
    try {
      const done = await exportRecording(take.recording.id, `${this.title} - ${takeName(take.number)}`);
      if (done) this.exported = take.number;
    } catch {
      this.error = "output";
    }
  }
}

export const music = new MusicStore();
