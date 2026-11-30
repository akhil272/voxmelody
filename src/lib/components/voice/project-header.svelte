<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import PencilIcon from "@lucide/svelte/icons/pencil";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import ImportButton from "#lib/components/voice/import-button.svelte";
  import VersionsMenu from "#lib/components/voice/versions-menu.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, RECENT_PROJECTS, ROUTES } from "#lib/constants.js";
  import * as projects from "#lib/projects/api.js";
  import type { ProjectSummary } from "#lib/projects/types.js";
  import { formatDate, formatTime } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice.project;
  let renaming = $state(false);
  let open = $state(false);
  let recent = $state<ProjectSummary[]>([]);
  const title = $derived(voice.project?.title ?? copy.untitled);

  async function showRecent(next: boolean) {
    open = next;
    if (next) recent = (await projects.listProjects().catch(() => [])).slice(0, RECENT_PROJECTS);
  }

  async function openProject(id: string) {
    open = false;
    await voice.openProject(id);
  }
</script>

<PageHeader title={COPY.nav.voice}>
  {#snippet heading()}
    <div class="flex min-w-0 flex-1 flex-col gap-0.5">
      <p class="text-xs font-medium tracking-wide text-muted-foreground uppercase">{COPY.nav.voice}</p>
      <div class="flex min-w-0 items-center gap-2">
        {#if renaming && voice.project}
          <TitleEditor
            {title}
            oncancel={() => (renaming = false)}
            onsave={async (next: string) => {
              await voice.renameProject(next);
              renaming = false;
            }}
          />
        {:else}
          <h1 class="truncate text-2xl font-semibold" {title}>{title}</h1>
          {#if voice.project}
            <Button
              variant="ghost"
              size="icon"
              aria-label={copy.rename}
              title={copy.rename}
              onclick={() => (renaming = true)}
            >
              <PencilIcon />
            </Button>
          {/if}
        {/if}
        <span class="shrink-0 text-sm text-muted-foreground" aria-live="polite">
          {#if voice.saveError}{copy.notSaved}{:else if voice.saved}{copy.saved}{/if}
        </span>
      </div>
    </div>
  {/snippet}
  {#snippet actions()}
    <ImportButton />
    <VersionsMenu />
    <Button variant="outline" onclick={() => voice.newProject()}>
      <PlusIcon />
      {copy.new}
    </Button>
    <Popover bind:open={() => open, showRecent}>
      <PopoverTrigger>
        {#snippet child({ props })}
          <Button variant="outline" {...props}>
            {copy.recent}
            <ChevronDownIcon />
          </Button>
        {/snippet}
      </PopoverTrigger>
      <PopoverContent class="w-80 p-2" align="end">
        <div class="flex flex-col">
          {#each recent as project (project.id)}
            <button
              type="button"
              class="flex items-center gap-2 rounded-lg px-2 py-2 text-left transition-colors outline-none hover:bg-muted focus-visible:bg-muted"
              onclick={() => openProject(project.id)}
            >
              <span class="flex min-w-0 flex-1 flex-col">
                <span class="truncate text-sm font-medium">{project.title}</span>
                <span class="truncate text-xs text-muted-foreground tabular-nums">
                  {copy.details(formatTime(project.durationMs / 1000), formatDate(project.updatedMs))}
                </span>
              </span>
              {#if project.id === voice.project?.id}<CheckIcon class="size-4 shrink-0 text-primary" />{/if}
            </button>
          {:else}
            <p class="px-2 py-4 text-center text-sm text-muted-foreground">{copy.none}</p>
          {/each}
          <div class="mt-1 border-t pt-1">
            <Button variant="link" size="sm" href={ROUTES.library} onclick={() => (open = false)}>{copy.showAll}</Button>
          </div>
        </div>
      </PopoverContent>
    </Popover>
  {/snippet}
</PageHeader>
