import { COPY } from "#lib/constants.js";
import * as projects from "#lib/projects/api.js";
import type { Dialogue, Project, Speaker, SpeakerChange } from "#lib/projects/types.js";
import { detectDialogue, newSpeakerName, nextSpeaker } from "#lib/utils.js";
import { voice } from "./store.svelte.js";
import type { VoiceChoice } from "./types.js";

/** Speakers of the open project, and setting up a conversation found in its script. */
class Speakers {
  /** A conversation being set up, with the voice chosen for each name so far. */
  setup = $state<{ dialogue: Dialogue; voices: (VoiceChoice | null)[] } | null>(null);
  error = $state(false);

  list = $derived<Speaker[]>(voice.project?.speakers ?? []);
  /** A conversation in the script that has not been set up or dismissed. */
  found = $derived.by(() => {
    const project = voice.project;
    if (!project || project.speakers.length > 0 || project.dialogueDismissed) return null;
    return detectDialogue(voice.script);
  });

  /** `whole` shows the project's voice again too, for changes that can set it. */
  async #change(run: (id: string) => Promise<Project>, whole = false) {
    await voice.save();
    const id = voice.project?.id;
    if (!id) return;
    this.error = false;
    try {
      const project = await run(id);
      if (whole) await voice.restored(project);
      else voice.adopt(project);
    } catch {
      this.error = true;
    }
  }

  /** A new speaker with this voice; the project's own voice becomes the narrator. */
  add(choice: VoiceChoice) {
    const name = newSpeakerName(this.list, COPY.voice.speakers.speaker);
    const { model, id } = choice.voice;
    return this.#change((project) => projects.addSpeaker(project, name, COPY.voice.speakers.narrator, model, id));
  }

  change(speaker: number, change: SpeakerChange) {
    return this.#change((project) => projects.changeSpeaker(project, speaker, change));
  }

  /** With one speaker left, the project has their voice again. */
  remove(speaker: number, to: number) {
    return this.#change((project) => projects.removeSpeaker(project, speaker, to), true);
  }

  /** Gives these sentences' paragraphs to a speaker. */
  assign(ids: number[], speaker: number) {
    return this.#change((project) => projects.setSpeaker(project, ids, speaker));
  }

  /** Gives a sentence's paragraph to the next speaker in the list. */
  next(id: number) {
    const project = voice.project;
    const sentence = project?.sentences.find((item) => item.id === id);
    const next = project && sentence ? nextSpeaker(project, sentence) : undefined;
    if (next) return this.assign([id], next.id);
  }

  startSetup() {
    if (this.found) this.setup = { dialogue: this.found, voices: this.found.names.map(() => null) };
  }

  /** Creates the speakers with their chosen voices and removes the names from the script. */
  async finishSetup() {
    const setup = this.setup;
    const id = voice.project?.id;
    if (!setup || !id || setup.voices.some((choice) => choice === null)) return;
    await voice.save();
    const voices = setup.voices.map((choice) => ({ model: choice!.voice.model, voice: choice!.voice.id }));
    this.error = false;
    try {
      await voice.restored(await projects.setUpDialogue(id, setup.dialogue, voices));
      this.setup = null;
    } catch {
      this.error = true;
    }
  }

  /** Natural conversation on or off; the next Generate renders what changed. */
  async setNatural(on: boolean) {
    const id = voice.project?.id;
    if (!id) return;
    await voice.save();
    this.error = false;
    try {
      // The project reloads when the change is announced.
      await projects.setNatural(id, on);
    } catch {
      this.error = true;
    }
  }

  /** Keeps the labels as text; the offer is not made again for this project. */
  async dismiss() {
    const id = voice.project?.id;
    if (!id) return;
    await projects.dismissDialogue(id).catch(() => undefined);
    const project = voice.project;
    if (project?.id === id) voice.project = { ...project, dialogueDismissed: true };
  }
}

export const speakers = new Speakers();
