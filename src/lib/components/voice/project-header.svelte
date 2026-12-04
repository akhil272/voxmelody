<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import PencilIcon from "@lucide/svelte/icons/pencil";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import ImportButton from "#lib/components/voice/import-button.svelte";
  import NewProjectDialog from "#lib/components/voice/new-project-dialog.svelte";
  import VersionsMenu from "#lib/components/voice/versions-menu.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, RECENT_PROJECTS, ROUTES } from "#lib/constants.js";
  import * as projects from "#lib/projects/api.js";
  import type { ProjectSummary } from "#lib/projects/types.js";
  import { cn, formatDate, formatTime } from "#lib/utils.js";
  import { exporter } from "#lib/voice/exporter.svelte.js";
  import { playback } from "#lib/voice/playback.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice.project;
  const exportCopy = COPY.voice.exporter;
  let renaming = $state(false);
  let open = $state(false);
  let starting = $state(false);
  let recent = $state<ProjectSummary[]>([]);
  const title = $derived(voice.project?.title ?? copy.untitled);
  /** Export needs audio; while it runs the button says what it is doing. */
  const exportLabel = $derived(
    exporter.state !== "idle" ? exportCopy[exporter.state] : exporter.done !== null ? exportCopy.done(exporter.done) : exportCopy.button,
  );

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
          <!-- The title renames in place; the pencil shows that it can. -->
          <button
            type="button"
            class="group flex min-w-0 items-center gap-2 rounded-md text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40 disabled:cursor-default"
            title={voice.project ? copy.rename : undefined}
            aria-label={voice.project ? `${copy.rename}: ${title}` : title}
            disabled={!voice.project}
            onclick={() => (renaming = true)}
          >
            <h1 class="truncate text-2xl font-semibold">{title}</h1>
            {#if voice.project}
              <PencilIcon class="size-4 shrink-0 text-muted-foreground opacity-0 transition-opacity group-hover:opacity-100 group-focus-visible:opacity-100" />
            {/if}
          </button>
        {/if}
        <span class="flex shrink-0 items-center gap-1.5 text-xs text-muted-foreground" aria-live="polite">
          {#if voice.saveError || voice.saved}
            <span class={cn("size-1.5 rounded-full", voice.saveError ? "bg-destructive" : "bg-success")}></span>
            {voice.saveError ? copy.notSaved : copy.saved}
          {/if}
        </span>
      </div>
    </div>
  {/snippet}
  {#snippet actions()}
    <div class="flex items-center gap-1">
      <Button variant="ghost" size="sm" onclick={() => (starting = true)}>
        <PlusIcon />
        {copy.new}
      </Button>
      <Popover bind:open={() => open, showRecent}>
        <PopoverTrigger>
          {#snippet child({ props })}
            <Button variant="ghost" size="sm" {...props}>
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
                  <span class="flex items-center gap-1.5">
                    <span class="truncate text-sm font-medium">{project.title}</span>
                    <span class="shrink-0 rounded bg-muted px-1.5 text-[0.625rem] font-medium text-muted-foreground">
                      {project.mode === "quick" ? COPY.voice.modes.quick : copy.chapterCount(project.chapterCount)}
                    </span>
                  </span>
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
    </div>
    <div class="h-5 w-px bg-border"></div>
    <div class="flex items-center gap-2">
      <ImportButton size="sm" />
      {#if voice.mode === "studio"}<VersionsMenu />{/if}
      <Button size="sm" disabled={!voice.project || !playback.url || exporter.state !== "idle"} onclick={() => void exporter.show()}>
        {#if exporter.done !== null && exporter.state === "idle"}<CheckIcon />{:else}<DownloadIcon />{/if}
        {exportLabel}
      </Button>
    </div>
  {/snippet}
</PageHeader>
<NewProjectDialog bind:open={starting} />
