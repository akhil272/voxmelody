import { isTauri } from "@tauri-apps/api/core";
import { AUTO, AUTOSAVE_DELAY, DEFAULT_PAUSE, DEFAULT_SPEED, INTERACTIVE_SENTENCES, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
import { estimateRender } from "#lib/jobs/api.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import type { Job } from "#lib/jobs/types.js";
import { exportRecording, listRecordings, loadRecording } from "#lib/library/api.js";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import * as projects from "#lib/projects/api.js";
import type { OwnChange, Project, ProjectVoice } from "#lib/projects/types.js";
import { playback } from "./playback.svelte.js";
import { loadTake } from "#lib/takes/api.js";
import type { Clip } from "#lib/takes/types.js";
import { closestVoice, countCharacters, modelName, projectStatus, sampleText, toVoiceError, voiceKey } from "#lib/utils.js";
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
  /** The open project; null until its first words are saved. */
  project = $state<Project | null>(null);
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
  /** A render of the open project is queued or running. */
  rendering = $state(false);
  /** Sentences the running render started with, for "Rendering 2 of 5". */
  renderTotal = $state(0);

  available = $derived(this.voices.filter(({ model }) => model === models.selected("voice")?.id));
  voice = $derived(closestVoice(this.available, this.choice));
  length = $derived(countCharacters(this.script));
  status = $derived(projectStatus(this.project));
  ready = $derived(
    !!this.voice && this.script.trim() !== "" && this.length <= MAX_SCRIPT_LENGTH && this.status !== "upToDate",
  );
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
      const cloned = model.id === models.cloning?.id;
      return [{ voice, key: voiceKey(model, voice), modelName: modelName(model), cloned }];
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
    await this.#loadRender();
    void this.#autoRender();
  }

  /** Saves the open project and starts an empty one. */
  async newProject() {
    await this.save();
    await projects.newProject(this.project?.id ?? null);
    playback.unload();
    this.project = null;
    this.script = "";
    this.saved = false;
    this.pendingAll = false;
    this.#lastSaved = "";
    this.#lastSettings = "";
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
      const project = await projects.saveProject(this.project?.id ?? null, this.script, settings);
      this.#lastSaved = snapshot;
      this.#lastSettings = JSON.stringify(settings);
      this.saveError = false;
      if (project) this.project = project;
      this.saved = !!project;
      // A change to the whole project's voice waits for Update all, so a slip never starts a long render.
      if (voiceChanged && project && project.sentences.some((sentence) => sentence.outOfDate)) this.pendingAll = true;
      if (project && !project.sentences.some((sentence) => sentence.outOfDate)) this.pendingAll = false;
      void this.#autoRender();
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

  /** The project as Rust has it now, keeping the script being typed. */
  async #reload() {
    const id = this.project?.id;
    if (!id) return;
    const project = await projects.readProject(id).catch(() => null);
    if (project && this.project?.id === id) this.project = { ...project, script: this.project.script };
  }

  /** Renders edited sentences on their own once a project has been generated. */
  async #autoRender() {
    const project = this.project;
    if (!project || project.libraryId === null || this.pendingAll || this.rendering) return;
    const waiting = project.sentences.filter((sentence) => sentence.outOfDate && !sentence.failed).length;
    if (waiting === 0 && !project.renderOutOfDate) return;
    await this.#render(project.id, waiting <= INTERACTIVE_SENTENCES);
  }

  /**
   * Runs one render of the project and shows its result; edits made meanwhile render next.
   * `start` queues it, and `extra` counts takes asked for on top of out-of-date sentences.
   */
  async #render(id: string, interactive: boolean, start = () => projects.renderProject(id, interactive), extra = 0) {
    this.error = null;
    this.rendering = true;
    const waiting = this.project?.sentences.filter((sentence) => sentence.outOfDate && !sentence.failed).length ?? 0;
    this.renderTotal = waiting + extra;
    try {
      const job = await start();
      this.jobId = job;
      const done = await jobs.waitFor(job);
      if (done.state === "failed" && done.id === this.jobId) this.error = toVoiceError(done.error);
    } catch (error) {
      const code = toVoiceError(error);
      this.error = code === "cancelled" ? null : code;
    } finally {
      this.rendering = false;
    }
    if (this.project?.id !== id) return;
    await this.#reload();
    await this.#loadRender();
    // Cancelling stops here; anything edited during the render goes next.
    if (this.job?.state !== "cancelled") void this.#autoRender();
  }

  /** New readings of some sentences: one plays at once, more wait in the take list to be compared. */
  async newTakes(ids: number[], count: number) {
    await this.save();
    const project = this.project;
    if (!project || ids.length === 0 || this.rendering) return;
    await this.#render(project.id, true, () => projects.newTakes(project.id, ids, count), ids.length * count);
  }

  /** Shows a project Rust changed, keeping the script being typed, and renders what that needs. */
  adopt(project: Project) {
    if (this.project?.id !== project.id) return;
    this.project = { ...project, script: this.project.script };
    void this.#autoRender();
  }

  /** Shows a restored version and joins its takes again. */
  async restored(project: Project) {
    this.#apply(project);
    await this.#loadRender();
    void this.#autoRender();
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
    void this.#autoRender();
  }

  async cancelRender() {
    if (this.jobId !== null) await jobs.cancel(this.jobId);
  }

  /** Changes the voice, speed, pause after or lock of some sentences; they render on their own. */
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

  /** The caret moved to another sentence: an edit waiting to save goes now, so it renders at once. */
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

  /** Exports the project's Current render. */
  async export() {
    const project = this.project;
    if (project?.libraryId === null || project?.libraryId === undefined) return;
    this.error = null;
    try {
      this.exported = await exportRecording(project.libraryId, project.title);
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
