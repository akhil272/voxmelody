import { EXPORT_NOTICE_MS } from "#lib/constants.js";
import { jobs } from "#lib/jobs/store.svelte.js";
import * as projects from "#lib/projects/api.js";
import type { ExportChoices, ExportError } from "#lib/projects/types.js";
import { exportChoices, exportSentences, staleSentences, toExportError } from "#lib/utils.js";
import { voice } from "./store.svelte.js";

/** The export dialog and the export it starts. */
class Exporter {
  open = $state(false);
  choices = $state<ExportChoices>(exportChoices(null));
  /** The sentences selected in the editor, for a Selection range. */
  selection = $state<number[]>([]);
  state = $state<"idle" | "updating" | "exporting">("idle");
  error = $state<ExportError | null>(null);
  /** Files written by the last export, shown briefly. */
  done = $state<number | null>(null);
  #doneTimer: ReturnType<typeof setTimeout> | null = null;

  /** Sentences in the chosen range whose audio does not match the script. */
  stale = $derived(voice.project ? staleSentences(exportSentences(voice.project, this.choices, this.selection)) : 0);

  /** Opens the dialog once the latest edits are saved, so it knows what is out of date. */
  async show() {
    await voice.save();
    this.choices = exportChoices(voice.project);
    if (this.choices.range === "selection" && this.selection.length === 0) this.choices.range = "whole";
    if (this.choices.range === "chapter" && this.choices.chapter >= (voice.project?.chapters.length ?? 0)) {
      this.choices.range = "whole";
    }
    this.error = null;
    this.open = true;
  }

  /** Renders what is out of date in the project, then exports. */
  async updateAndExport() {
    this.state = "updating";
    try {
      await voice.save();
      if (voice.rendering && voice.jobId !== null) await jobs.waitFor(voice.jobId);
      await voice.updateAll();
    } finally {
      this.state = "idle";
    }
    await this.run(false);
  }

  /** Exports; `anyway` keeps audio that no longer matches the script, with captions of what it says. */
  async run(anyway: boolean) {
    const project = voice.project;
    if (!project) return;
    await voice.save();
    this.error = null;
    this.state = "exporting";
    try {
      const done = await projects.exportProject(project.id, $state.snapshot(this.choices), this.selection, anyway);
      if (done) this.#showDone(done.files);
    } catch (error) {
      this.error = toExportError(error);
    } finally {
      this.state = "idle";
    }
  }

  #showDone(files: number) {
    this.done = files;
    if (this.#doneTimer) clearTimeout(this.#doneTimer);
    this.#doneTimer = setTimeout(() => (this.done = null), EXPORT_NOTICE_MS);
  }
}

export const exporter = new Exporter();
