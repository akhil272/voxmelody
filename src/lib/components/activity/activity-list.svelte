<script lang="ts">
  import JobRow from "#lib/components/activity/job-row.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";

  let { onopen }: { onopen: () => void } = $props();

  const copy = COPY.activity;
  const sections = $derived([
    { title: copy.running, items: jobs.running },
    { title: copy.waiting, items: jobs.waiting },
    { title: copy.finished, items: jobs.finished },
  ]);
</script>

<h2 class="font-heading text-base font-semibold">{copy.title}</h2>
{#if jobs.stopped.length > 0}
  <div class="flex flex-col gap-3 rounded-lg bg-warning-muted p-3">
    <p class="text-sm text-warning">{copy.stopped(jobs.stopped.length)}</p>
    <div class="flex gap-2">
      <Button size="sm" onclick={() => jobs.resume()}>{copy.resume}</Button>
      <Button size="sm" variant="outline" onclick={() => jobs.discard()}>{copy.discard}</Button>
    </div>
  </div>
{/if}
{#each sections as { title, items } (title)}
  {#if items.length > 0}
    <section class="flex flex-col gap-2">
      <h3 class="text-xs font-medium text-muted-foreground">{title}</h3>
      <ul class="divide-y">
        {#each items as job (job.id)}<JobRow {job} {onopen} />{/each}
      </ul>
    </section>
  {/if}
{/each}
{#if jobs.listed.length === 0}<p class="text-sm text-muted-foreground">{copy.empty}</p>{/if}
