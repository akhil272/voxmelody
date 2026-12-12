<script lang="ts">
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import JobRow from "#lib/components/activity/job-row.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";

  let { onopen }: { onopen: () => void } = $props();

  const copy = COPY.activity;
  const sections = $derived([
    { title: copy.running, items: jobs.running, waiting: false },
    { title: copy.waiting, items: jobs.waiting, waiting: true },
    { title: copy.finished, items: jobs.finished, waiting: false },
  ]);
  /** The waiting job being dragged. */
  let dragged = $state<number | null>(null);

  function ordering(id: number, index: number) {
    return {
      onmove: (offset: number) => jobs.move(id, index + offset),
      ondragstart: () => (dragged = id),
      ondrop: () => {
        if (dragged !== null && dragged !== id) void jobs.move(dragged, index);
        dragged = null;
      },
    };
  }
</script>

<div class="flex items-center justify-between gap-2">
  <h2 class="font-heading text-base font-semibold">{copy.title}</h2>
  {#if jobs.paused || jobs.waiting.length > 0}
    <Button size="sm" variant="outline" onclick={() => jobs.setPaused(!jobs.paused)}>
      {#if jobs.paused}<PlayIcon />{copy.unpause}{:else}<PauseIcon />{copy.pause}{/if}
    </Button>
  {/if}
</div>
{#if jobs.paused}<p class="text-sm text-muted-foreground" role="status">{copy.paused}</p>{/if}
{#if jobs.stopped.length > 0}
  <div class="flex flex-col gap-3 rounded-lg bg-warning-muted p-3">
    <p class="text-sm text-warning">{copy.stopped(jobs.stopped.length)}</p>
    <div class="flex gap-2">
      <Button size="sm" onclick={() => jobs.resume()}>{copy.resume}</Button>
      <Button size="sm" variant="outline" onclick={() => jobs.discard()}>{copy.discard}</Button>
    </div>
  </div>
{/if}
{#each sections as { title, items, waiting } (title)}
  {#if items.length > 0}
    <section class="flex flex-col gap-2">
      <h3 class="text-xs font-medium text-muted-foreground">{title}</h3>
      <ul class="divide-y">
        {#each items as job, index (job.id)}
          <JobRow {job} {onopen} ordering={waiting && items.length > 1 ? ordering(job.id, index) : undefined} />
        {/each}
      </ul>
    </section>
  {/if}
{/each}
{#if jobs.listed.length === 0}<p class="text-sm text-muted-foreground">{copy.empty}</p>{/if}
