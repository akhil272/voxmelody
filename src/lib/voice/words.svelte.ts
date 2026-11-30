import { isTauri } from "@tauri-apps/api/core";
import { jobs } from "#lib/jobs/store.svelte.js";
import * as projects from "#lib/projects/api.js";
import type { Rule, WordScope } from "#lib/projects/types.js";
import { loadTake } from "#lib/takes/api.js";
import { effectiveWords, sameWord } from "#lib/utils.js";
import { voice } from "./store.svelte.js";

/** Words said another way: the open project's and everyone's. */
class WordsStore {
  project = $state<Rule[]>([]);
  all = $state<Rule[]>([]);
  error = $state(false);
  /** A sentence with a new spelling is rendering or playing. */
  hearing = $state<"rendering" | "playing" | null>(null);
  /** The words that apply in the open project. */
  effective = $derived(effectiveWords(this.project, this.all));
  #audio: HTMLAudioElement | null = null;
  #job: number | null = null;

  /** Reads the words of a project, or only everyone's. */
  async load(id: string | null) {
    if (!isTauri()) return;
    const words = await projects.listWords(id).catch(() => null);
    if (!words) return;
    this.project = words.project;
    this.all = words.all;
  }

  /** The rule for a word and where it applies, if one exists. */
  find(word: string): { rule: Rule; scope: WordScope } | null {
    const probe: Rule = { word: word.trim(), say: "", matchCase: false };
    const own = this.project.find((rule) => sameWord(rule, probe));
    if (own) return { rule: own, scope: "project" };
    const shared = this.all.find((rule) => sameWord(rule, probe));
    return shared ? { rule: shared, scope: "all" } : null;
  }

  /** Saves a word; every sentence with it renders again on its own. */
  async save(rule: Rule, scope: WordScope, previous: string | null) {
    const id = voice.project?.id ?? null;
    this.error = false;
    try {
      const changed = await projects.saveWord(id, rule, scope, previous);
      if (changed) voice.adopt(changed);
      await this.load(id);
      return true;
    } catch {
      this.error = true;
      return false;
    }
  }

  async remove(rule: Rule, scope: WordScope) {
    const id = voice.project?.id ?? null;
    const changed = await projects.removeWord(id, rule.word, scope).catch(() => null);
    if (changed) voice.adopt(changed);
    await this.load(id);
  }

  /** Renders the sentence with the word said the new way and plays it; again stops it. */
  async hear(sentence: number, rule: Rule) {
    if (this.hearing) return this.stop();
    const project = voice.project;
    if (!project) return;
    this.hearing = "rendering";
    try {
      const id = await projects.hearWord(project.id, sentence, rule);
      this.#job = id;
      const job = await jobs.waitFor(id);
      if (this.#job !== id || job.state !== "finished" || !job.result) return;
      const audio = new Audio(await loadTake(job.result.id));
      this.#audio = audio;
      this.hearing = "playing";
      const done = () => {
        if (this.#audio === audio) this.#clear();
      };
      audio.addEventListener("ended", done);
      await audio.play().catch(done);
    } catch {
      this.#clear();
    } finally {
      if (this.hearing === "rendering") this.hearing = null;
      this.#job = null;
    }
  }

  async stop() {
    const job = this.#job;
    this.#clear();
    if (job !== null) await jobs.cancel(job);
  }

  #clear() {
    if (this.#audio) {
      this.#audio.pause();
      URL.revokeObjectURL(this.#audio.src);
      this.#audio = null;
    }
    this.#job = null;
    this.hearing = null;
  }
}

export const words = new WordsStore();
