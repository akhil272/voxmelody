<script lang="ts">
  import AudioLinesIcon from "@lucide/svelte/icons/audio-lines";
  import FolderIcon from "@lucide/svelte/icons/folder";
  import TrashIcon from "@lucide/svelte/icons/trash-2";
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import RecordingCard from "#lib/components/library/recording-card.svelte";
  import EmptyPage from "#lib/components/shared/empty-page.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { COPY, DEFAULT_LIBRARY_FILTER, LIBRARY_FILTERS } from "#lib/constants.js";
  import { library } from "#lib/library/store.svelte.js";
  import { renderProject } from "#lib/projects/api.js";
  import type { LibraryFilter } from "#lib/library/types.js";
  import { filterRecordings } from "#lib/utils.js";

  const copy = COPY.library;
  let filter = $state<LibraryFilter>(DEFAULT_LIBRARY_FILTER);
  let selecting = $state(false);
  let confirming = $state(false);
  const selected = new SvelteSet<number>();
  const shown = $derived(filterRecordings(library.recordings, filter));
  // Only recordings on screen count, so a filter never hides what Delete removes.
  const chosen = $derived(shown.filter(({ id }) => selected.has(id)).map(({ id }) => id));
  const allChosen = $derived(shown.length > 0 && chosen.length === shown.length);
  const withProjects = $derived(shown.some(({ id, project }) => project && selected.has(id)));
  /** Voice projects among the chosen recordings, each once. */
  const chosenProjects = $derived([
    ...new Set(shown.flatMap(({ id, project }) => (project && selected.has(id) ? [project] : []))),
  ]);
  let queued = $state(false);

  /** Queues every chosen project's changed sentences in the background, one after another. */
  async function renderChosen() {
    for (const id of chosenProjects) await renderProject(id, false).catch(() => undefined);
    queued = true;
    stopSelecting();
  }

  onMount(() => {
    void library.refresh();
    return () => library.stop();
  });

  function stopSelecting() {
    selecting = false;
    selected.clear();
  }

  function toggleAll() {
    if (allChosen) selected.clear();
    else for (const { id } of shown) selected.add(id);
  }

  async function deleteChosen() {
    confirming = false;
    const ids = chosen;
    await library.deleteMany(ids);
    for (const id of ids) selected.delete(id);
    if (library.recordings.length === 0) stopSelecting();
  }
</script>

<!-- Files may be moved while the app is in the background. -->
<svelte:window onfocus={() => library.refresh()} />

{#if library.recordings.length > 0}
  <div class="flex flex-col gap-3 p-8">
    <div class="mb-2 flex flex-wrap items-center justify-between gap-3">
      <h1 class="text-2xl font-semibold">{COPY.nav.library}</h1>
      <div class="flex flex-wrap items-center gap-2">
        <Segmented
          label={copy.filter}
          value={filter}
          options={LIBRARY_FILTERS}
          onchange={(value) => (filter = value as LibraryFilter)}
        />
        {#if !selecting}
          <Button variant="outline" onclick={() => (selecting = true)}>{copy.select}</Button>
        {/if}
      </div>
    </div>
    {#if queued && !selecting}
      <p class="text-sm text-muted-foreground" role="status">{copy.rendering}</p>
    {/if}
    {#if selecting}
      <div class="sticky top-0 z-10 flex flex-wrap items-center gap-2 rounded-xl border bg-card p-2 pl-4 shadow-xs">
        <span class="flex-1 text-sm font-medium tabular-nums" aria-live="polite">{copy.selected(chosen.length)}</span>
        <Button variant="ghost" onclick={toggleAll} disabled={shown.length === 0}>
          {allChosen ? copy.clearSelection : copy.selectAll}
        </Button>
        {#if chosenProjects.length > 0}
          <Button variant="outline" onclick={() => void renderChosen()}>
            <AudioLinesIcon />
            {copy.renderProjects(chosenProjects.length)}
          </Button>
        {/if}
        <Button variant="destructive" disabled={chosen.length === 0} onclick={() => (confirming = true)}>
          <TrashIcon />
          {copy.deleteSelected(chosen.length)}
        </Button>
        <Button variant="outline" onclick={stopSelecting}>{copy.cancelSelect}</Button>
      </div>
    {/if}
    {#each shown as recording (recording.id)}
      <RecordingCard
        {recording}
        {selecting}
        selected={selected.has(recording.id)}
        onselect={(value) => (value ? selected.add(recording.id) : selected.delete(recording.id))}
      />
    {:else}
      <p class="py-12 text-center text-sm text-muted-foreground">{copy.noneOfKind}</p>
    {/each}
  </div>
{:else if library.loadError}
  <p role="alert" class="p-8 text-sm text-destructive">{copy.errors[library.loadError]}</p>
{:else if library.loaded}
  <EmptyPage title={COPY.nav.library} {...COPY.pages.library} icon={FolderIcon} />
{/if}

<AlertDialog
  bind:open={confirming}
  title={copy.deleteManyTitle(chosen.length)}
  description={withProjects ? copy.deleteManyProjectsDescription : copy.deleteDescription}
  confirm={copy.delete}
  cancel={copy.keep}
  onconfirm={() => void deleteChosen()}
/>
