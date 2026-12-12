<script lang="ts">
  import AudioLinesIcon from "@lucide/svelte/icons/audio-lines";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import FolderIcon from "@lucide/svelte/icons/folder";
  import SearchIcon from "@lucide/svelte/icons/search";
  import TrashIcon from "@lucide/svelte/icons/trash-2";
  import { onMount } from "svelte";
  import { SvelteSet } from "svelte/reactivity";
  import ClearMenu from "#lib/components/library/clear-menu.svelte";
  import LibraryDesk from "#lib/components/library/library-desk.svelte";
  import RecordingRow from "#lib/components/library/recording-row.svelte";
  import EmptyPage from "#lib/components/shared/empty-page.svelte";
  import OptionSelect from "#lib/components/shared/option-select.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { Input } from "#lib/components/ui/input/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { COPY, DEFAULT_LIBRARY_FILTER, DEFAULT_LIBRARY_SORT, LIBRARY_FILTERS, LIBRARY_SORTS } from "#lib/constants.js";
  import { player } from "#lib/library/player.svelte.js";
  import { library } from "#lib/library/store.svelte.js";
  import type { LibraryFilter, LibrarySort } from "#lib/library/types.js";
  import { models } from "#lib/models/store.svelte.js";
  import { renderProject } from "#lib/projects/api.js";
  import {
    filterRecordings,
    findRecording,
    formatBytes,
    recordingsBytes,
    searchRecordings,
    sortRecordings,
  } from "#lib/utils.js";

  const copy = COPY.library;
  let filter = $state<LibraryFilter>(DEFAULT_LIBRARY_FILTER);
  let sort = $state<LibrarySort>(DEFAULT_LIBRARY_SORT);
  let query = $state("");
  let queued = $state(false);
  let searchBox = $state<HTMLElement | null>(null);

  const shown = $derived(
    sortRecordings(searchRecordings(filterRecordings(library.recordings, filter), query, models.catalog), sort),
  );
  /** What plays on the desk: the chosen recording, or the newest. */
  const current = $derived(findRecording(sortRecordings(library.recordings, "newest"), player.selectedId));

  const selected = new SvelteSet<number>();
  let anchor: number | null = null;
  // Only recordings on screen count, so a filter never hides what Delete removes.
  const chosen = $derived(shown.filter(({ id }) => selected.has(id)));
  const chosenIds = $derived(chosen.map(({ id }) => id));
  const exportable = $derived(chosen.filter(({ available }) => available).map(({ id }) => id));
  const allChosen = $derived(shown.length > 0 && chosen.length === shown.length);
  /** Voice projects among the chosen recordings, each once. */
  const chosenProjects = $derived([...new Set(chosen.flatMap(({ project }) => (project ? [project] : [])))]);

  /** What the confirmation deletes; `clear` names a whole kind. */
  let confirming = $state(false);
  let doomed = $state<number[]>([]);
  let clear = $state<LibraryFilter | null>(null);
  let understood = $state(false);
  const doomedRecordings = $derived(library.recordings.filter(({ id }) => doomed.includes(id)));
  const doomedProjects = $derived(doomedRecordings.some(({ project }) => project));
  const question = $derived.by(() => {
    if (clear) {
      const describe = doomedProjects ? copy.clearProjectsDescription : copy.clearDescription;
      const size = formatBytes(recordingsBytes(doomedRecordings));
      return { title: copy.clearTitles[clear], description: describe(doomed.length, size), confirm: copy.clears[clear] };
    }
    if (doomed.length === 1 && doomedProjects) {
      return { title: copy.deleteProjectTitle, description: copy.deleteProjectDescription, confirm: copy.delete };
    }
    return {
      title: copy.deleteManyTitle(doomed.length),
      description: doomedProjects ? copy.deleteManyProjectsDescription : copy.deleteDescription,
      confirm: copy.delete,
    };
  });

  const problem = $derived(library.loadError ?? library.error?.value ?? player.error);

  onMount(() => void library.refresh());

  function check(id: number, checked: boolean, range: boolean) {
    const ids = shown.map((recording) => recording.id);
    const from = range && anchor !== null ? ids.indexOf(anchor) : -1;
    const to = ids.indexOf(id);
    const span = from < 0 ? [id] : ids.slice(Math.min(from, to), Math.max(from, to) + 1);
    for (const each of span) {
      if (checked) selected.add(each);
      else selected.delete(each);
    }
    anchor = id;
  }

  function selectAll() {
    for (const { id } of shown) selected.add(id);
  }

  function ask(ids: number[], kind: LibraryFilter | null = null) {
    doomed = ids;
    clear = kind;
    understood = false;
    confirming = ids.length > 0;
  }

  async function deleteDoomed() {
    confirming = false;
    const ids = doomed;
    await library.deleteMany(ids);
    for (const id of ids) selected.delete(id);
  }

  /** Queues every chosen project's changed sentences in the background, one after another. */
  async function renderChosen() {
    const ids = chosenProjects;
    selected.clear();
    for (const id of ids) await renderProject(id, false).catch(() => undefined);
    queued = true;
  }

  function resetFilters() {
    query = "";
    filter = DEFAULT_LIBRARY_FILTER;
  }

  function find(event: KeyboardEvent) {
    event.preventDefault();
    searchBox?.querySelector("input")?.focus();
  }

  function shortcut(event: KeyboardEvent) {
    const target = event.target as HTMLElement;
    if (confirming || event.defaultPrevented || target.closest("[role=listbox], [role=dialog]")) return;
    const command = event.ctrlKey || event.metaKey;
    const key = event.key.toLowerCase();
    if (command && key === "f") return find(event);
    if (target.closest("input:not([type=range]), textarea")) return;
    if (key === "/") find(event);
    else if (command && key === "a") {
      event.preventDefault();
      selectAll();
    } else if (key === "delete" && chosen.length > 0) ask(chosenIds);
    else if (key === "escape") selected.clear();
    else if (key === " " && !target.closest("button") && current?.available) {
      event.preventDefault();
      player.toggle(current.id);
    }
  }
</script>

<!-- Files may be moved while the app is in the background. -->
<svelte:window onfocus={() => library.refresh()} onkeydown={shortcut} />

{#if current}
  <div class="flex h-full flex-col gap-4 p-6">
    <header class="flex shrink-0 items-center gap-3">
      <div class="mr-auto min-w-0">
        <h1 class="text-2xl font-semibold">{COPY.nav.library}</h1>
        <p class="text-xs text-muted-foreground tabular-nums">
          {copy.summary(library.recordings.length, formatBytes(recordingsBytes(library.recordings)))}
        </p>
      </div>
      <div bind:this={searchBox} class="relative w-64">
        <SearchIcon class="pointer-events-none absolute top-1/2 left-3 size-4 -translate-y-1/2 text-muted-foreground" />
        <Input class="h-10 pl-9" type="search" aria-label={copy.search} placeholder={copy.search} bind:value={query} />
      </div>
      <ClearMenu
        onclear={(kind: LibraryFilter) => ask(filterRecordings(library.recordings, kind).map(({ id }) => id), kind)}
      />
    </header>

    <LibraryDesk recording={current} ondelete={() => ask([current.id])} />

    {#if problem}
      <p role="alert" class="shrink-0 text-sm text-destructive">{copy.errors[problem]}</p>
    {:else if queued}
      <p class="shrink-0 text-sm text-muted-foreground" role="status">{copy.rendering}</p>
    {/if}

    <div class="flex h-10 shrink-0 items-center gap-2">
      {#if chosen.length > 0}
        <span class="mr-auto text-sm font-medium tabular-nums" aria-live="polite">{copy.selected(chosen.length)}</span>
        <Button variant="ghost" onclick={() => selected.clear()}>{copy.clearSelection}</Button>
        {#if chosenProjects.length > 0}
          <Button variant="outline" onclick={() => void renderChosen()}>
            <AudioLinesIcon />
            {copy.renderProjects(chosenProjects.length)}
          </Button>
        {/if}
        <Button variant="outline" disabled={exportable.length === 0} onclick={() => library.exportMany(exportable)}>
          <DownloadIcon />
          {copy.export}
        </Button>
        <Button variant="destructive" onclick={() => ask(chosenIds)}>
          <TrashIcon />
          {copy.deleteSelected(chosen.length)}
        </Button>
      {:else}
        <Segmented
          label={copy.filter}
          value={filter}
          options={LIBRARY_FILTERS}
          onchange={(value) => (filter = value as LibraryFilter)}
        />
        <OptionSelect
          class="ml-auto w-36"
          label={copy.sort}
          value={sort}
          options={LIBRARY_SORTS}
          onchange={(value: string) => (sort = value as LibrarySort)}
        />
      {/if}
    </div>

    <Card
      class="min-h-0 flex-1 gap-0 overflow-hidden p-0 [--library-columns:1.25rem_minmax(0,1fr)_7rem_3rem_10.5rem_4rem]"
      aria-label={copy.list}
    >
      {#if shown.length > 0}
        <div class="min-h-0 flex-1 overflow-y-auto">
          <div
            class="sticky top-0 z-10 grid h-10 grid-cols-(--library-columns) items-center gap-3 border-b bg-card px-4 text-xs font-medium text-muted-foreground"
          >
            <Checkbox
              label={allChosen ? copy.clearSelection : copy.selectAll}
              hideLabel
              bind:checked={() => allChosen, (next: boolean) => (next ? selectAll() : selected.clear())}
            />
            <span>{copy.columns.title}</span>
            <span>{copy.columns.type}</span>
            <span>{copy.columns.length}</span>
            <span>{copy.columns.created}</span>
          </div>
          <ul>
            {#each shown as recording (recording.id)}
              <RecordingRow
                {recording}
                current={recording.id === current.id}
                checked={selected.has(recording.id)}
                oncheck={(checked: boolean, range: boolean) => check(recording.id, checked, range)}
                ondelete={() => ask([recording.id])}
              />
            {/each}
          </ul>
        </div>
      {:else}
        <div class="flex flex-1 flex-col items-center justify-center gap-3 p-6">
          <p class="text-sm text-muted-foreground">{copy.noMatch}</p>
          <Button variant="outline" onclick={resetFilters}>{copy.resetFilters}</Button>
        </div>
      {/if}
    </Card>
  </div>
{:else if library.loadError}
  <p role="alert" class="p-8 text-sm text-destructive">{copy.errors[library.loadError]}</p>
{:else if library.loaded}
  <EmptyPage title={COPY.nav.library} {...COPY.pages.library} icon={FolderIcon} />
{/if}

<AlertDialog
  bind:open={confirming}
  title={question.title}
  description={question.description}
  confirm={question.confirm}
  cancel={copy.keep}
  disabled={clear === "all" && !understood}
  onconfirm={() => void deleteDoomed()}
>
  {#if clear === "all"}
    <div class="pt-2"><Checkbox label={copy.clearConfirm} bind:checked={understood} /></div>
  {/if}
</AlertDialog>
