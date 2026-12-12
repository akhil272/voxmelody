<script lang="ts">
  import BrowseDialog from "#lib/components/shared/browse-dialog.svelte";
  import DeleteProjectDialog from "#lib/components/voice/delete-project-dialog.svelte";
  import { COPY } from "#lib/constants.js";
  import * as projects from "#lib/projects/api.js";
  import type { ProjectSummary } from "#lib/projects/types.js";
  import { formatDate, formatTime, type BrowseItem } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";

  let { open = $bindable() }: { open: boolean } = $props();

  const copy = COPY.voice.project;
  let list = $state<ProjectSummary[]>([]);
  let loaded = $state(false);
  let deleting = $state<BrowseItem | null>(null);
  const items = $derived(
    list.map(({ id, title, durationMs, updatedMs }) => ({
      id,
      title,
      updatedMs,
      detail: copy.details(formatTime(durationMs / 1000), formatDate(updatedMs)),
    })),
  );

  async function load() {
    list = await projects.listProjects().catch(() => []);
    loaded = true;
  }

  $effect(() => {
    if (open) void load();
  });
</script>

<!-- Every project, including ones never generated, which have no Library recording yet. -->
<BrowseDialog
  bind:open
  title={copy.all}
  description={copy.allDescription}
  search={copy.search}
  none={loaded ? copy.none : ""}
  {items}
  current={voice.project?.id ?? null}
  onopen={(id: string) => {
    open = false;
    void voice.openProject(id);
  }}
  ondelete={(item: BrowseItem) => (deleting = item)}
/>
<DeleteProjectDialog bind:project={deleting} ondeleted={load} />
