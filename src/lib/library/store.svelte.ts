import { isTauri } from "@tauri-apps/api/core";
import { mix } from "#lib/mix/store.svelte.js";
import * as sessions from "#lib/music/api.js";
import { music } from "#lib/music/store.svelte.js";
import { toLibraryError } from "#lib/utils.js";
import { voice } from "#lib/voice/store.svelte.js";
import * as api from "./api.js";
import * as projects from "#lib/projects/api.js";
import type { ProjectSummary } from "#lib/projects/types.js";
import { player } from "./player.svelte.js";
import type { FiledTake, LibraryError, Recording, SaveFolder } from "./types.js";

/** Something that happened to one recording. */
interface Notice<T> {
  id: number;
  value: T;
}

class LibraryStore {
  recordings = $state<Recording[]>([]);
  loaded = $state(false);
  error = $state<Notice<LibraryError> | null>(null);
  exportedIds = $state<number[]>([]);
  loadError = $state<LibraryError | null>(null);
  saveFolder = $state<SaveFolder | null>(null);
  saveFolderError = $state<LibraryError | null>(null);
  /** Voice projects by id, for their cards. */
  projects = $state<Record<string, ProjectSummary>>({});
  /** Music session takes by recording, for their artwork and numbers. */
  takes = $state<Record<number, FiledTake>>({});

  voices = $derived(this.recordings.filter(({ kind, available }) => kind === "voice" && available));
  tracks = $derived(this.recordings.filter(({ kind, available }) => kind === "music" && available));

  async init() {
    if (!isTauri()) return;
    await api.onLibraryChanged(() => void this.refresh());
    await this.refresh();
  }

  async refresh() {
    if (!isTauri()) return;
    try {
      this.recordings = await api.listRecordings();
      this.loadError = null;
      const list = await projects.listProjects().catch(() => []);
      this.projects = Object.fromEntries(list.map((project) => [project.id, project]));
      const filed = await sessions.listSessions().catch(() => []);
      this.takes = Object.fromEntries(
        filed.flatMap(({ id, recordings }) => recordings.map(({ recording, number }) => [recording, { session: id, number }])),
      );
    } catch (error) {
      this.loadError = toLibraryError(error);
    }
    this.loaded = true;
  }

  async loadSaveFolder() {
    if (!isTauri()) return;
    await this.#runFolder(async () => {
      this.saveFolder = await api.readSaveFolder();
    });
  }

  changeSaveFolder() {
    return this.#runFolder(async () => {
      if (await api.changeSaveFolder()) this.saveFolder = await api.readSaveFolder();
    });
  }

  restoreSaveFolder() {
    return this.#runFolder(async () => {
      await api.restoreSaveFolder();
      this.saveFolder = await api.readSaveFolder();
    });
  }

  async #runFolder(action: () => Promise<unknown>) {
    this.saveFolderError = null;
    try {
      await action();
    } catch (error) {
      this.saveFolderError = toLibraryError(error);
    }
  }

  rename(id: number, title: string) {
    return this.#run(id, () => api.renameRecording(id, title));
  }

  async export({ id, title }: Recording) {
    this.exportedIds = [];
    await this.#run(id, async () => {
      if (await api.exportRecording(id, title)) this.exportedIds = [id];
    });
  }

  /** Copies several recordings to a folder. */
  async exportMany(ids: number[]) {
    this.exportedIds = [];
    await this.#run(ids[0] ?? 0, async () => {
      if (await api.exportRecordings(ids)) this.exportedIds = ids;
    });
  }

  relink(id: number) {
    return this.#run(id, () => api.relinkRecording(id));
  }

  /** Deletes recordings and their files at once; an error is reported against the first. */
  async deleteMany(ids: number[]) {
    player.release(ids);
    await this.#run(ids[0] ?? 0, async () => {
      try {
        await api.deleteRecordings(ids);
      } finally {
        // Studios let go of every clip that is now gone, even after a partial failure.
        const left = new Set((await api.listRecordings()).map(({ id }) => id));
        for (const id of ids.filter((id) => !left.has(id))) {
          voice.forget(id);
          music.forget(id);
          mix.forget(id);
        }
      }
    });
  }

  async #run(id: number, action: () => Promise<unknown>) {
    this.error = null;
    try {
      await action();
    } catch (error) {
      this.error = { id, value: toLibraryError(error) };
    }
    await this.refresh();
  }
}

export const library = new LibraryStore();
