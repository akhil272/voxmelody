import { isTauri } from "@tauri-apps/api/core";
import { models } from "#lib/models/store.svelte.js";
import { preferences } from "#lib/preferences/store.svelte.js";
import * as projects from "#lib/projects/api.js";
import { flaggedSentences, offersListening } from "#lib/utils.js";
import { voice } from "./store.svelte.js";

/** The pack that hears takes back. */
export const LISTENING_PACK = "listening";

/** The listening check in Voice Studio: flagged sentences, OK, and the one-time offer. */
class ListeningStore {
  installed = $derived(models.isInstalled(LISTENING_PACK));
  flagged = $derived(flaggedSentences(voice.project?.sentences ?? []));
  /** Offered once, after the first long render, while the check is not installed. */
  offered = $derived(
    !this.installed &&
      !preferences.listeningOffered &&
      !!models.find(LISTENING_PACK) &&
      offersListening(voice.project?.sentences ?? [], voice.rendering),
  );

  /** Hears what the open project has not been heard yet; nothing happens without the model. */
  listen() {
    const id = voice.project?.id;
    if (id && this.installed && isTauri()) void projects.listenProject(id).catch(() => undefined);
  }

  /** Marks sentences as fine until their text changes. */
  async markFine(ids: number[]) {
    const id = voice.project?.id;
    if (!id) return;
    await projects.markFine(id, ids).catch(() => undefined);
  }

  /** Get: downloads the check; the offer is not shown again either way. */
  get() {
    preferences.setListeningOffered();
    void models.download(LISTENING_PACK);
  }

  dismiss() {
    preferences.setListeningOffered();
  }
}

export const listening = new ListeningStore();
