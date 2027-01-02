import { isTauri } from "@tauri-apps/api/core";
import { AUTO, AUTOSAVE_DELAY, DEFAULT_PAUSE, DEFAULT_SPEED, INTERACTIVE_SENTENCES, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
import { estimateRender } from "#lib/jobs/api.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import type { Job } from "#lib/jobs/types.js";
import { listRecordings, loadRecording } from "#lib/library/api.js";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import * as projects from "#lib/projects/api.js";
import type { OwnChange, Project, ProjectMode, ProjectVoice } from "#lib/projects/types.js";
import { playback } from "./playback.svelte.js";
import { loadTake } from "#lib/takes/api.js";
import type { Clip } from "#lib/takes/types.js";
import {
  closestVoice,
  sharesLanguage,
  countCharacters,
  modelName,
  projectStatus,
  sampleText,
  toVoiceError,
  voiceKey,
} from "#lib/utils.js";
import * as api from "./api.js";
import type { ProjectStart, SampleKey, SpeechRequest, Voice, VoiceChoice, VoiceError } from "./types.js";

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
  steps = $state(AUTO);
  previewId = $state<number | null>(null);
  previewing = $state(false);
  /** Seconds the script should take; null before the voice has run here. */
  estimate = $state<number | null>(null);
  clip = $state<Clip | null>(null);
  error = $state<VoiceError | null>(null);
  sample = $state<Sample | null>(null);
  #preview: HTMLAudioElement | null = null;
  #sampleAudio: HTMLAudioElement | null = null;
  #sampleJob: number | null = null;
  #sampleToken = 0;
  /** The open project; null until its first words are saved. */
  project = $state<Project | null>(null);
  /** How the empty editor invites a script: one voice, a conversation or a book. */
  start = $state<ProjectStart>("quick");
  /** The mode of a project not saved yet; a saved one keeps its own. */
  #pendingMode = $state<ProjectMode>("studio");
  mode = $derived<ProjectMode>(this.project?.mode ?? this.#pendingMode);
  /** Counts projects opened or started, so views can set themselves up again for each one. */
  opened = $state(0);
  /** Scripts and chapters as they were before changes made outside a text box, for Undo. */
  #history: { script: string; chapters: string[] }[] = [];
  /** Shown quietly after each save. */
  saved = $state(false);
  saveError = $state(false);
  #saveTimer: ReturnType<typeof setTimeout> | null = null;
  /** The script and voice as last saved, so unchanged pages are not written again. */
  #lastSaved = "";
  /** Saves run one after another, so two quick saves never create two projects. */
  #saving: Promise<void> = Promise.resolve();
  /** The voice settings as last saved, to tell a project-wide voice change from typing. */
  #lastSettings = "";
  /** A project-wide voice or speed change waits for Update all. */
  pendingAll = $state(false);
  /**
   * Renders in flight, by project: the job once it is queued, and the sentences it started with.
   * Each project has its own, so opening another project never shows or cancels this one's.
   */
  renders = $state<Record<string, { job: number | null; total: number }>>({});
  /** Reading the project again after a change; changes meanwhile ask for one more read. */
  #reloading: Promise<void> | null = null;
  #reloadAgain = false;

  available = $derived(this.voices.filter(({ model }) => model === models.selected("voice")?.id));
  voice = $derived(closestVoice(this.available, this.choice));
  length = $derived(countCharacters(this.script));
  status = $derived(projectStatus(this.project));
  ready = $derived(
    !!this.voice && this.script.trim() !== "" && this.length <= MAX_SCRIPT_LENGTH && this.status !== "upToDate",
  );
  /** The open project's render, if one is queued or running. */
  #active = $derived(this.project ? this.renders[this.project.id] : undefined);
  rendering = $derived(!!this.#active);
  renderTotal = $derived(this.#active?.total ?? 0);
  jobId = $derived(this.#active?.job ?? null);
  job = $derived(jobs.find(this.jobId));
  /** What keeps Generate from running, if anything. */
  needs = $derived(!this.voice ? ("voice" as const) : this.script.trim() === "" ? ("script" as const) : null);
  /**
   * The voice settings a project keeps. They belong to the project, so hiding Advanced never changes it;
   * quality steps apply only to the family that has them.
   */
  settings = $derived.by((): ProjectVoice | null => {
    const { voice } = this;
    if (!voice) return null;
    const steps = models.find(voice.model)?.voice?.family === "supertonic" ? this.steps : AUTO;
    return { model: voice.model, voice: voice.id, speed: this.speed, pause: this.pause, steps };
  });

  /** Every voice of the installed models, one size per family, as the picker lists them. */
  choices = $derived.by((): VoiceChoice[] => {
    const installed = new Map(models.installedFamilies("voice").map((model) => [model.id, model]));
    return this.voices.flatMap((voice) => {
      const model = installed.get(voice.model);
      if (!model) return [];
      const cloned = !!voice.cloned;
      const expressive = !!model.voice?.delivery;
      return [{ voice, key: voiceKey(model, voice), modelName: modelName(model), cloned, expressive }];
    });
  });
  /** The chosen voice as the picker shows it. */
  current = $derived(this.choices.find(({ voice }) => voice.id === this.voice?.id && voice.model === this.voice.model));

  async init() {
    if (!isTauri()) return;
    await this.refresh();
    // Sentences fill in as a render finishes them.
    await projects.onProjectChanged((id) => {
      if (id === this.project?.id) void this.#reload();
    });
    await this.openProject(null).catch(() => undefined);
  }

  /** Opens a project, or the last one; the studio starts empty when there is none. */
  async openProject(id: string | null) {
    await this.save();
    if (id && id === this.project?.id) return;
    const project = await projects.openProject(id);
    if (!project) return;
    playback.unload();
    this.#apply(project);
    this.opened += 1;
    await this.#loadRender();
    void this.#rejoin();
  }

  /** Saves the open project and starts an empty one, ready for the kind of script chosen. */
  async newProject(start: ProjectStart = "quick") {
    await this.save();
    this.start = start;
    this.#pendingMode = "studio";
    this.#history = [];
    await projects.newProject(this.project?.id ?? null);
    playback.unload();
    this.project = null;
    this.script = "";
    this.saved = false;
    this.pendingAll = false;
    this.#lastSaved = "";
    this.#lastSettings = "";
    this.opened += 1;
  }

  /** Keeps the script as it is now, before a change made outside a text box, so Undo can bring it back. */
  remember() {
    this.#history = [...this.#history.slice(-49), { script: this.script, chapters: this.project?.chapters ?? [] }];
  }

  /** Brings back the script and chapters from before the last remembered change. */
  async undo() {
    const last = this.#history.pop();
    if (!last) return false;
    this.script = last.script;
    await this.save();
    const id = this.project?.id;
    if (id && JSON.stringify(last.chapters) !== JSON.stringify(this.project?.chapters ?? [])) {
      await projects.setChapters(id, last.chapters, false).catch(() => undefined);
      const project = await projects.readProject(id).catch(() => null);
      if (project) this.adopt(project);
    }
    return true;
  }

  /** Deletes a project and its audio; when it was open, the latest other project opens, or an empty one. */
  async deleteProject(id: string) {
    const job = this.renders[id]?.job;
    if (job !== null && job !== undefined) await jobs.cancel(job);
    const open = this.project?.id === id;
    if (open) {
      // An edit waiting to save would bring the project back.
      if (this.#saveTimer) clearTimeout(this.#saveTimer);
      this.#saveTimer = null;
      await this.#saving;
    }
    await projects.deleteProject(id);
    if (!open || this.project?.id !== id) return;
    playback.unload();
    this.project = null;
    this.script = "";
    this.#history = [];
    this.#lastSaved = this.#snapshot();
    const next = (await projects.listProjects().catch(() => []))[0];
    if (next) await this.openProject(next.id);
    else await this.newProject();
  }

  async renameProject(title: string) {
    if (!this.project) return;
    const renamed = await projects.renameProject(this.project.id, title).catch(() => null);
    if (renamed) this.project = renamed;
  }

  /** Saves after a short pause in typing or changing the voice. */
  scheduleSave() {
    if (this.#snapshot() === this.#lastSaved) return;
    this.saved = false;
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = setTimeout(() => void this.save(), AUTOSAVE_DELAY);
  }

  /** Saves now when anything changed. */
  save() {
    if (this.#saveTimer) clearTimeout(this.#saveTimer);
    this.#saveTimer = null;
    this.#saving = this.#saving.then(() => this.#saveNow());
    return this.#saving;
  }

  async #saveNow() {
    const snapshot = this.#snapshot();
    const settings = this.settings;
    if (!isTauri() || !settings || snapshot === this.#lastSaved) return;
    const voiceChanged = !!this.#lastSettings && JSON.stringify(settings) !== this.#lastSettings;
    try {
      const project = await projects.saveProject(
        this.project?.id ?? null,
        this.script,
        settings,
        this.project ? undefined : this.#pendingMode,
      );
      this.#lastSaved = snapshot;
      this.#lastSettings = JSON.stringify(settings);
      this.saveError = false;
      if (project) this.project = project;
      this.saved = !!project;
      // A change to the whole project's voice waits for Update all, so a slip never starts a long render.
      if (voiceChanged && project && project.sentences.some((sentence) => sentence.outOfDate)) this.pendingAll = true;
      if (project && !project.sentences.some((sentence) => sentence.outOfDate)) this.pendingAll = false;
      void this.#rejoin();
    } catch {
      this.saveError = true;
    }
  }

  #snapshot() {
    return JSON.stringify({ script: this.script, voice: this.settings });
  }

  /** Shows a project's script and voice as they were saved. */
  #apply(project: Project) {
    const { voice: settings } = project;
    this.project = project;
    this.script = project.script;
    this.#history = [];
    this.speed = settings.speed;
    this.pause = settings.pause;
    this.steps = settings.steps;
    preferences.setModel("voice", settings.model);
    this.choice = this.voices.find(({ model, id }) => model === settings.model && id === settings.voice) ?? null;
    this.#lastSaved = JSON.stringify({ script: project.script, voice: settings });
    this.#lastSettings = JSON.stringify(settings);
    this.pendingAll = false;
    this.saved = true;
  }

  /** Loads the project's Current render into the player, keeping its place. */
  async #loadRender() {
    const id = this.project?.libraryId ?? null;
    if (id === null) return playback.unload();
    try {
      const recording = (await listRecordings()).find((item) => item.id === id);
      if (!recording) return playback.unload();
      playback.load(await loadRecording(id), recording.durationMs);
    } catch {
      playback.unload();
    }
  }

  /**
   * The project as Rust has it now, keeping the script being typed. Renders send a change for
   * every sentence, so reads never overlap: changes during a read ask for one more.
   */
  #reload() {
    if (this.#reloading) {
      this.#reloadAgain = true;
      return this.#reloading;
    }
    this.#reloading = (async () => {
      do {
        this.#reloadAgain = false;
        const id = this.project?.id;
        if (!id) return;
        const project = await projects.readProject(id).catch(() => null);
        if (project && this.project?.id === id) this.project = { ...project, script: this.project.script };
      } while (this.#reloadAgain);
    })().finally(() => (this.#reloading = null));
    return this.#reloading;
  }

  /**
   * Joins the takes again when only the join is out of date, as after a pause or take change.
   * Speech is made only when asked for: Generate, Update, Retry or New take, never while typing.
   */
  async #rejoin() {
    const project = this.project;
    if (!project || project.libraryId === null || !project.renderOutOfDate || this.renders[project.id]) return;
    if (project.sentences.some((sentence) => sentence.outOfDate)) return;
    await this.#render(project.id, true);
  }

  /** Renders whatever is out of date now: edited sentences, then the join. */
  async update() {
    await this.save();
    const project = this.project;
    if (!project || this.renders[project.id]) return;
    this.pendingAll = false;
    const waiting = project.sentences.filter((sentence) => sentence.outOfDate && !sentence.failed).length;
    await this.#render(project.id, waiting <= INTERACTIVE_SENTENCES);
  }

  /**
   * Runs one render of the project and shows its result; edits made meanwhile render next.
   * `start` queues it, and `extra` counts takes asked for on top of out-of-date sentences.
   */
  async #render(id: string, interactive: boolean, start = () => projects.renderProject(id, interactive), extra = 0) {
    if (this.renders[id]) return;
    this.error = null;
    const waiting = this.project?.sentences.filter((sentence) => sentence.outOfDate && !sentence.failed).length ?? 0;
    this.renders[id] = { job: null, total: waiting + extra };
    const cancelled = await this.#follow(id, start).finally(() => delete this.renders[id]);
    // Another project may be open now; its own edits render on their own.
    if (this.project?.id !== id) return void this.#rejoin();
    await this.#reload();
    await this.#loadRender();
    // Edits made during the render wait for Update; only a join that fell behind runs again.
    if (!cancelled) void this.#rejoin();
  }

  /** Queues a project's render and waits for it; true when it was cancelled. Errors show only on that project. */
  async #follow(id: string, start: () => Promise<number>): Promise<boolean> {
    try {
      const job = await start();
      if (this.renders[id]) this.renders[id].job = job;
      const done = await jobs.waitFor(job);
      if (done.state === "failed" && this.project?.id === id) this.error = toVoiceError(done.error);
      return done.state === "cancelled";
    } catch (error) {
      const code = toVoiceError(error);
      if (this.project?.id === id) this.error = code === "cancelled" ? null : code;
      return code === "cancelled";
    }
  }

  /** New readings of some sentences: one plays at once, more wait in the take list to be compared. */
  async newTakes(ids: number[], count: number) {
    await this.save();
    const project = this.project;
    if (!project || ids.length === 0 || this.renders[project.id]) return;
    await this.#render(project.id, true, () => projects.newTakes(project.id, ids, count), ids.length * count);
  }

  /** Shows a project Rust changed, keeping the script being typed, and joins again when that is all it needs. */
  adopt(project: Project) {
    if (this.project?.id !== project.id) return;
    this.project = { ...project, script: this.project.script };
    void this.#rejoin();
  }

  /** Shows a restored version and joins its takes again. */
  async restored(project: Project) {
    this.#apply(project);
    await this.#loadRender();
    void this.#rejoin();
  }

  /** Renders every out-of-date sentence after a change to the whole project's voice. */
  async updateAll() {
    this.pendingAll = false;
    if (this.project) await this.#render(this.project.id, false);
  }

  /** Lets failed sentences try again. */
  async retry() {
    if (!this.project) return;
    this.project = await projects.retrySentences(this.project.id);
    await this.update();
  }

  /** Cancels the open project's render, never another project's. */
  async cancelRender() {
    if (this.jobId !== null) await jobs.cancel(this.jobId);
  }

  /** Changes the voice, speed, pause after or lock of some sentences; new speech waits for Update. */
  async changeSentences(ids: number[], change: OwnChange) {
    await this.save();
    const project = this.project;
    if (!project || ids.length === 0) return;
    const changed = await projects.changeSentences(project.id, ids, change).catch(() => null);
    if (changed) this.adopt(changed);
  }

  /** Clears every sentence's own voice and lock. */
  resetOwnVoices() {
    const ids = this.project?.sentences.filter(({ own }) => own.voice || own.locked).map(({ id }) => id) ?? [];
    return this.changeSentences(ids, { reset: true });
  }

  /** Plays sentences: from the Current render when it has them as they are, else one take on its own. */
  async playSentences(ids: number[]) {
    const project = this.project;
    if (!project || ids.length === 0) return;
    const chosen = project.sentences.filter(({ id }) => ids.includes(id));
    const spans = project.spans.filter(({ id }) => ids.includes(id));
    const fresh = chosen.every(({ outOfDate }) => !outOfDate) && spans.length === chosen.length && !project.renderOutOfDate;
    if (fresh && playback.url && spans.length > 0) {
      return playback.playRange(spans[0].startMs, spans[spans.length - 1].endMs);
    }
    const first = chosen.find(({ take }) => take);
    if (!first?.take) return;
    const url = await projects.loadSentence(project.id, first.take).catch(() => null);
    if (url) await playback.playSentence(first.id, url);
  }

  /** The caret moved to another sentence: an edit waiting to save goes now, so its state shows at once. */
  leaveSentence() {
    if (this.#saveTimer) void this.save();
  }

  async refresh() {
    this.voices = await api.listVoices();
  }

  /** A voice's name from its model and id; the id when the voice is gone. */
  voiceName(model: string, id: string) {
    return this.voices.find((item) => item.model === model && item.id === id)?.name ?? id;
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

  /** Moves to an installed voice that speaks a language, when the chosen one does not. */
  matchLanguage(language: string) {
    if (!language || (this.voice && sharesLanguage(this.voice, language))) return;
    const match = this.choices.find(({ voice }) => sharesLanguage(voice, language));
    if (match) this.choose(match);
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

  /** The first render of a project: every sentence, as one job that may run behind others. */
  async generate() {
    if (!this.ready) return;
    await this.save();
    const project = this.project;
    if (!project) return;
    this.pendingAll = false;
    await this.#render(project.id, false);
  }

  async cancelPreview() {
    if (this.previewId !== null) await jobs.cancel(this.previewId);
  }

  /** Drops a clip that was deleted from the library; deleting a project's card deletes the project. */
  forget(id: number) {
    if (this.project?.libraryId === id) {
      this.project = null;
      this.script = "";
      this.#lastSaved = "";
      this.saved = false;
      playback.unload();
    }
    if (this.clip?.id !== id) return;
    URL.revokeObjectURL(this.clip.url);
    this.clip = null;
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
      pause: this.pause,
      threads: AUTO,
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
      const job = await jobs.waitFor(id);
      if (job.state === "failed") this.error = toVoiceError(job.error);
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
