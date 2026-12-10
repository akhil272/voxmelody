<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import CircleAlertIcon from "@lucide/svelte/icons/circle-alert";
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import PencilIcon from "@lucide/svelte/icons/pencil";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import PageHeader from "#lib/components/shared/page-header.svelte";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import DeleteProjectDialog from "#lib/components/voice/delete-project-dialog.svelte";
  import NewProjectDialog from "#lib/components/voice/new-project-dialog.svelte";
  import ProjectsDialog from "#lib/components/voice/projects-dialog.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, RECENT_PROJECTS } from "#lib/constants.js";
  import * as projects from "#lib/projects/api.js";
  import type { ProjectSummary } from "#lib/projects/types.js";
  import { formatDate, formatTime } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const copy = COPY.voice.project;
  let renaming = $state(false);
  let open = $state(false);
  let starting = $state(false);
  let listed = $state<ProjectSummary[]>([]);
  const recent = $derived(listed.slice(0, RECENT_PROJECTS));
  let all = $state(false);
  let deleting = $state<{ id: string; title: string } | null>(null);
  const title = $derived(voice.project?.title ?? copy.untitled);

  async function showRecent(next: boolean) {
    open = next;
    if (next) listed = await projects.listProjects().catch(() => []);
  }

  async function openProject(id: string) {
    open = false;
    await voice.openProject(id);
  }
</script>

<PageHeader title={COPY.nav.voice}>
  {#snippet heading()}
    <div class="flex min-w-0 flex-1 flex-col gap-1">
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
        <!-- The title opens the project menu: new, rename, delete and recent drafts sit with the document they affect. -->
        <Popover bind:open={() => open, showRecent}>
          <PopoverTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                class="group flex min-w-0 items-center gap-2 self-start rounded-lg pr-1 text-left outline-none hover:bg-muted/70 focus-visible:ring-3 focus-visible:ring-ring/40"
                aria-label={`${copy.menu}: ${title}`}
              >
                <h1 class="truncate text-[2rem] leading-tight font-semibold tracking-[-0.04em]">{title}</h1>
                <ChevronDownIcon class="size-5 shrink-0 text-muted-foreground transition-colors group-hover:text-foreground" />
              </button>
            {/snippet}
          </PopoverTrigger>
          <PopoverContent class="max-h-(--bits-popover-content-available-height) w-80 overflow-y-auto p-1.5 [scrollbar-width:thin]" align="start">
            <div class="flex flex-col">
              <MenuItem
                onclick={() => {
                  open = false;
                  starting = true;
                }}
              >
                <span class="flex items-center gap-2.5"><PlusIcon class="size-4 text-muted-foreground" />{copy.newProject}</span>
              </MenuItem>
              {#if voice.project}
                <MenuItem
                  onclick={() => {
                    open = false;
                    renaming = true;
                  }}
                >
                  <span class="flex items-center gap-2.5"><PencilIcon class="size-4 text-muted-foreground" />{copy.rename}</span>
                </MenuItem>
                <MenuItem
                  onclick={() => {
                    open = false;
                    deleting = voice.project;
                  }}
                >
                  <span class="flex items-center gap-2.5 text-destructive"><Trash2Icon class="size-4" />{copy.delete}</span>
                </MenuItem>
              {/if}
              <p class="mt-2 mb-1 border-t px-2 pt-2.5 text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">
                {copy.recent}
              </p>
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
              {#if listed.length > 0}<div class="mt-1 border-t pt-1">
                <Button
                  variant="link"
                  size="sm"
                  onclick={() => {
                    open = false;
                    all = true;
                  }}>{copy.showAll(listed.length)}</Button
                >
              </div>{/if}
            </div>
          </PopoverContent>
        </Popover>
      {/if}
      <!-- A small receipt under the document it describes. -->
      <span class="flex min-h-4 items-center gap-1.5 text-xs text-muted-foreground" aria-live="polite">
        {#if voice.saveError}
          <CircleAlertIcon class="size-3.5 text-destructive" />
          {copy.notSaved}
        {:else if voice.saved}
          <CircleCheckIcon class="size-3.5 text-success" />
          {copy.saved}
        {/if}
      </span>
    </div>
  {/snippet}
</PageHeader>
<NewProjectDialog bind:open={starting} />
<ProjectsDialog bind:open={all} />
<DeleteProjectDialog bind:project={deleting} />
