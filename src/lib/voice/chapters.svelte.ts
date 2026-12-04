import { COPY } from "#lib/constants.js";
import * as projects from "#lib/projects/api.js";
import { chapterBlocks, insertParagraph, newChapterTitle, removeText, replaceText, scriptBlocks } from "#lib/utils.js";
import { voice } from "./store.svelte.js";

/** The Studio's chapters: each is a heading paragraph of the script and the paragraphs after it. */
class ChaptersStore {
  /** The chapter shown in the Studio, by its place in the list. */
  active = $state(0);
  blocks = $derived(scriptBlocks(voice.script));
  list = $derived(chapterBlocks(this.blocks, voice.project?.chapters ?? []));
  current = $derived(this.list[Math.min(this.active, this.list.length - 1)]);

  select(index: number) {
    this.active = Math.max(0, Math.min(index, this.list.length - 1));
  }

  /** The chapter headings in order, as the project lists them. */
  #titles() {
    return this.list.flatMap(({ title }) => (title === null ? [] : [title]));
  }

  /** Writes the script and its chapter list, then shows the project as it now is. */
  async #commit(script: string, titles: string[]) {
    voice.script = script;
    await voice.save();
    const id = voice.project?.id;
    if (!id) return;
    await projects.setChapters(id, titles, false).catch(() => undefined);
    const project = await projects.readProject(id).catch(() => null);
    if (project) voice.adopt(project);
  }

  /** Adds a chapter at the end. Text written before any chapter becomes the first one. */
  async add() {
    const name = COPY.voice.chapters.numbered;
    let titles = this.#titles();
    let script = voice.script;
    voice.remember();
    if (titles.length === 0 && script.trim()) {
      titles = [name(1)];
      script = insertParagraph(script, titles[0], 0);
    }
    const title = newChapterTitle(titles, name);
    await this.#commit(insertParagraph(script, title), [...titles, title]);
    this.select(this.list.length - 1);
  }

  /** Renames a chapter; a chapter without a heading gets one. */
  async rename(index: number, title: string) {
    const chapter = this.list[index];
    const next = title.trim();
    if (!chapter || !next || next === chapter.title) return;
    voice.remember();
    const titles = this.#titles();
    const before = this.list.slice(0, index).filter(({ title }) => title !== null).length;
    if (chapter.heading) {
      titles[before] = next;
      await this.#commit(replaceText(voice.script, chapter.heading.from, chapter.heading.to, next), titles);
    } else {
      const at = chapter.blocks[0]?.from ?? voice.script.length;
      titles.splice(before, 0, next);
      await this.#commit(insertParagraph(voice.script, next, at), titles);
    }
  }

  /** Removes a chapter with its text; Undo brings it back. */
  async remove(index: number) {
    const chapter = this.list[index];
    const first = chapter?.heading ?? chapter?.blocks[0];
    if (!chapter || !first) return;
    voice.remember();
    const last = chapter.blocks.at(-1) ?? first;
    // By place, so two chapters with the same title keep the other one.
    const before = this.list.slice(0, index).filter(({ title }) => title !== null).length;
    const titles = this.#titles().filter((_, at) => chapter.title === null || at !== before);
    await this.#commit(removeText(voice.script, first.from, last.to), titles);
    this.select(index - 1);
  }
}

export const chapters = new ChaptersStore();
