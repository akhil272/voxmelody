import { MAX_NEW_TAKES } from "#lib/constants.js";
import * as projects from "#lib/projects/api.js";
import type { TakeView, VersionView } from "#lib/projects/types.js";
import { locateSentences, sameMoment } from "#lib/utils.js";
import { playback } from "./playback.svelte.js";
import { voice } from "./store.svelte.js";

/** Clip owners, so a take and a version never stop each other by mistake. */
const TAKE = "take:";
const VERSION = "version:";

/** The take list of one sentence, and the project's versions. */
class TakesStore {
  /** The sentence whose takes are shown; null when the list is closed. */
  sentence = $state<number | null>(null);
  list = $state<TakeView[]>([]);
  /** Takes play with the sentences either side. */
  context = $state(true);
  versions = $state<VersionView[]>([]);
  /** New take or Try 3 is rendering. */
  making = $state(false);
  #token = 0;

  open(id: number) {
    this.sentence = id;
    void this.refresh();
  }

  close() {
    this.sentence = null;
    this.list = [];
    if (playback.clip?.owner.startsWith(TAKE)) playback.stopClip();
  }

  /** Reads the list again; the newest request wins. */
  async refresh() {
    const project = voice.project;
    const id = this.sentence;
    if (!project || id === null) return;
    if (!project.sentences.some((sentence) => sentence.id === id)) return this.close();
    const token = ++this.#token;
    const list = await projects.listTakes(project.id, id).catch(() => null);
    if (token === this.#token && list && this.sentence === id) this.list = list;
  }

  /** Plays a take in the project. A take of earlier text brings that text back into the script. */
  async choose(take: TakeView) {
    await voice.save();
    const project = voice.project;
    const id = this.sentence;
    const sentence = project?.sentences.find((item) => item.id === id);
    if (!project || !sentence || take.inUse) return;
    if (take.text && take.text !== sentence.text) {
      const range = locateSentences(voice.script, project.sentences).find((item) => item.id === sentence.id);
      if (!range) return;
      voice.remember();
      voice.script = voice.script.slice(0, range.from) + take.text + voice.script.slice(range.to);
      await voice.save();
    }
    const changed = await projects.chooseTake(project.id, sentence.id, take.key).catch(() => null);
    if (changed) voice.adopt(changed);
    await this.refresh();
  }

  async remove(take: TakeView) {
    const project = voice.project;
    if (!project || this.sentence === null || take.inUse) return;
    if (playback.clip?.owner === TAKE + take.key) playback.stopClip();
    const changed = await projects.removeTake(project.id, this.sentence, take.key).catch(() => null);
    if (changed) voice.adopt(changed);
    await this.refresh();
  }

  async keep(take: TakeView) {
    const project = voice.project;
    if (!project) return;
    const changed = await projects.keepTake(project.id, take.key, !take.keep).catch(() => null);
    if (changed) voice.adopt(changed);
    await this.refresh();
  }

  isPlaying(take: TakeView) {
    return playback.clip?.owner === TAKE + take.key;
  }

  /** Plays a take, or stops it. Moving from one take to another keeps the moment in the sentence. */
  async play(take: TakeView) {
    if (this.isPlaying(take)) return playback.stopClip();
    const project = voice.project;
    const id = this.sentence;
    if (!project || id === null) return;
    const playing = playback.clip?.owner.startsWith(TAKE) ? playback.clip : null;
    const from = playing ? { positionMs: playback.clipMs, startMs: playing.startMs, endMs: playing.endMs } : null;
    const clip = await projects.loadTakeClip(project.id, id, take.key, this.context).catch(() => null);
    if (!clip) return;
    const fromMs = sameMoment(from, clip);
    await playback.playClip({ ...clip, owner: TAKE + take.key, sentence: id, fromMs });
  }

  /** New take plays at once; Try 3 makes three to compare. */
  async make(count: number) {
    if (this.sentence === null) return;
    this.making = true;
    try {
      await voice.newTakes([this.sentence], Math.min(count, MAX_NEW_TAKES));
    } finally {
      this.making = false;
    }
    await this.refresh();
  }

  async loadVersions() {
    const project = voice.project;
    this.versions = project ? await projects.listVersions(project.id).catch(() => []) : [];
  }

  isPlayingVersion(version: VersionView) {
    return playback.clip?.owner === VERSION + version.id;
  }

  stopVersion() {
    if (playback.clip?.owner.startsWith(VERSION)) playback.stopClip();
  }

  async playVersion(version: VersionView) {
    if (this.isPlayingVersion(version)) return playback.stopClip();
    const project = voice.project;
    if (!project) return;
    const url = await projects.loadVersion(project.id, version.id).catch(() => null);
    if (!url) return;
    await playback.playClip({ url, owner: VERSION + version.id, sentence: null, startMs: 0, endMs: 0, fromMs: 0 });
  }

  /** Brings back a version; the project as it was stays in the list. */
  async restore(version: VersionView) {
    await voice.save();
    const project = voice.project;
    if (!project) return;
    playback.stopClip();
    const restored = await projects.restoreVersion(project.id, version.id).catch(() => null);
    if (restored) await voice.restored(restored);
    await Promise.all([this.loadVersions(), this.refresh()]);
  }
}

export const takes = new TakesStore();
