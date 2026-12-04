import { DOCUMENT_TYPES, IMPORT_TYPES, MAX_SCRIPT_LENGTH } from "#lib/constants.js";
import * as projects from "#lib/projects/api.js";
import { chapterHeadings, countCharacters, foundChapters, importScript, type FoundChapter, type ImportedScript } from "#lib/utils.js";
import { voice } from "./store.svelte.js";

type ImportError = "unsupported" | "tooLong" | "unreadable" | "noText" | "tooLarge";

/** Brings a script in from a text, Markdown, DOCX or EPUB file. */
class Importer {
  /** A file read and waiting for a choice; a book shows the chapters found first. */
  pending = $state<{ name: string; imported: ImportedScript; chapters: FoundChapter[] } | null>(null);
  error = $state<ImportError | null>(null);
  /** Reading a book, which can take a moment. */
  reading = $state(false);
  /** Kept apart from `pending`, which the dialog clears as it closes. */
  #waiting: ImportedScript | null = null;

  /** Opens the file picker; every Import button and the Audiobook start share it. */
  pick() {
    const input = document.createElement("input");
    input.type = "file";
    input.accept = IMPORT_TYPES;
    input.addEventListener("change", () => {
      const file = input.files?.[0];
      if (file) void this.read(file);
    });
    input.click();
  }

  /** Reads a file; an empty script takes plain text at once, otherwise it waits for a choice. */
  async read(file: File) {
    this.error = null;
    const extension = file.name.toLowerCase().split(".").pop() ?? "";
    let imported: ImportedScript | null;
    if (DOCUMENT_TYPES.includes(extension)) {
      this.reading = true;
      try {
        imported = await projects.readDocument(file);
      } catch (code) {
        this.error = code === "empty" ? "noText" : code === "tooLarge" ? "tooLarge" : "unreadable";
        return;
      } finally {
        this.reading = false;
      }
    } else {
      let text: string;
      try {
        text = await file.text();
      } catch {
        this.error = "unreadable";
        return;
      }
      imported = importScript(file.name, text);
    }
    if (!imported) {
      this.error = "unsupported";
      return;
    }
    // Empty headings, such as a book's title above its first chapter, are not chapters.
    imported = { ...imported, headings: chapterHeadings(imported.script, imported.headings) };
    const chapters = foundChapters(imported.script, imported.headings);
    // A book's chapters are always shown before it is brought in.
    if (!voice.script.trim() && chapters.length === 0) return this.#apply(imported, false);
    this.#waiting = imported;
    this.pending = { name: file.name, imported, chapters };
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
    voice.remember();
    voice.script = next;
    await voice.save();
    // Headings are kept as chapter markers for export.
    const id = voice.project?.id;
    if (id && (headings.length > 0 || !add)) {
      await projects.setChapters(id, headings, add).catch(() => undefined);
      // The chapter list follows at once; a book opens in the Studio, where its chapters are.
      const project = await projects.readProject(id).catch(() => null);
      if (project) voice.adopt(project);
      if (headings.length > 0) await voice.setMode("studio");
    }
  }
}

export const importer = new Importer();
