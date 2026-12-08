<script lang="ts">
  import CheckIcon from "@lucide/svelte/icons/check";
  import Trash2Icon from "@lucide/svelte/icons/trash-2";
  import DeleteProjectDialog from "#lib/components/voice/delete-project-dialog.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Dialog } from "#lib/components/ui/dialog/index.js";
  import { COPY } from "#lib/constants.js";
  import * as projects from "#lib/projects/api.js";
  import type { ProjectSummary } from "#lib/projects/types.js";
  import { formatDate, formatTime } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  let { open = $bindable() }: { open: boolean } = $props();

  const copy = COPY.voice.project;
  let list = $state<ProjectSummary[]>([]);
  let deleting = $state<ProjectSummary | null>(null);

  async function load() {
    list = await projects.listProjects().catch(() => []);
  }

  $effect(() => {
    if (open) void load();
  });

  async function choose(id: string) {
    open = false;
    await voice.openProject(id);
  }
</script>

<!-- Every project, including ones never generated, which have no Library recording yet. -->
<Dialog bind:open title={copy.all} description={copy.allDescription} close={COPY.dialog.close}>
  <ul class="-mx-2 flex max-h-[60vh] flex-col overflow-y-auto [scrollbar-width:thin]">
    {#each list as project (project.id)}
      <li class="group flex items-center gap-1 rounded-lg pr-1 hover:bg-muted">
        <button
          type="button"
          class="flex min-w-0 flex-1 items-center gap-2 rounded-lg px-2 py-2 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40"
          onclick={() => choose(project.id)}
        >
          <span class="flex min-w-0 flex-1 flex-col">
            <span class="truncate text-sm font-medium">{project.title}</span>
            <span class="truncate text-xs text-muted-foreground tabular-nums">
              {copy.details(formatTime(project.durationMs / 1000), formatDate(project.updatedMs))}
            </span>
          </span>
          {#if project.id === voice.project?.id}<CheckIcon class="size-4 shrink-0 text-primary" />{/if}
        </button>
        <Button
          variant="ghost"
          size="icon"
          class="size-8 shrink-0 text-muted-foreground hover:text-destructive"
          aria-label={copy.deleteNamed(project.title)}
          title={copy.delete}
          onclick={() => (deleting = project)}
        >
          <Trash2Icon />
        </Button>
      </li>
    {:else}
      <li class="px-2 py-6 text-center text-sm text-muted-foreground">{copy.none}</li>
    {/each}
  </ul>
</Dialog>
<DeleteProjectDialog bind:project={deleting} ondeleted={load} />
