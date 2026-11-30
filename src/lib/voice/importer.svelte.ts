import { MAX_SCRIPT_LENGTH } from "#lib/constants.js";
import * as projects from "#lib/projects/api.js";
import { countCharacters, importScript, type ImportedScript } from "#lib/utils.js";
import { voice } from "./store.svelte.js";

type ImportError = "unsupported" | "tooLong" | "unreadable";

/** Brings a script in from a text or Markdown file. */
class Importer {
  /** A file read and waiting for Replace or Add to End. */
  pending = $state<{ name: string; imported: ImportedScript } | null>(null);
  error = $state<ImportError | null>(null);
  /** Kept apart from `pending`, which the dialog clears as it closes. */
  #waiting: ImportedScript | null = null;

  /** Reads a file; an empty script takes it at once, otherwise it waits for a choice. */
  async read(file: File) {
    this.error = null;
    let text: string;
    try {
      text = await file.text();
    } catch {
      this.error = "unreadable";
      return;
    }
    const imported = importScript(file.name, text);
    if (!imported) {
      this.error = "unsupported";
      return;
    }
    if (!voice.script.trim()) return this.#apply(imported, false);
    this.#waiting = imported;
    this.pending = { name: file.name, imported };
  }

  async choose(add: boolean) {
    const waiting = this.#waiting;
    this.#waiting = null;
    this.pending = null;
    if (waiting) await this.#apply(waiting, add);
  }

  cancel() {
    this.pending = null;
  }

  async #apply({ script, headings }: ImportedScript, add: boolean) {
    const next = add ? `${voice.script.trimEnd()}\n\n${script}` : script;
    if (countCharacters(next) > MAX_SCRIPT_LENGTH) {
      this.error = "tooLong";
      return;
    }
    voice.script = next;
    await voice.save();
    // Headings are kept as chapter markers for export.
    const id = voice.project?.id;
    if (id && (headings.length > 0 || !add)) await projects.setChapters(id, headings, add).catch(() => undefined);
  }
}

export const importer = new Importer();
