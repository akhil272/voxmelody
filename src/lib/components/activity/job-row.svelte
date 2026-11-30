<script lang="ts">
  import { goto } from "$app/navigation";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Progress } from "#lib/components/ui/progress/index.js";
  import { COPY, ROUTES } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import type { Job } from "#lib/jobs/types.js";
  import { formatTime, toPercent } from "#lib/utils.js";

  let { job, onopen }: { job: Job; onopen: () => void } = $props();

  const copy = COPY.activity;
  const tone = $derived(job.kind === "music" || job.kind === "song" ? "music" : "voice");
  const percent = $derived(toPercent(job.progress, 1));
  const detail = $derived.by(() => {
    if (job.state === "running") return COPY.music.percent(percent);
    if (job.state === "waiting") return copy.queued;
    if (job.state === "finished" && job.result) return formatTime(job.result.durationMs / 1000);
    return copy.states[job.state];
  });

  async function open() {
    onopen();
    await goto(ROUTES.library);
  }
</script>

<li class="flex flex-col gap-2 py-3 first:pt-0 last:pb-0">
  <div class="flex items-center gap-3">
    <div class="min-w-0 flex-1">
      <p class="truncate text-sm font-medium">{job.title || copy.kinds[job.kind]}</p>
      <p class="text-xs text-muted-foreground tabular-nums">
        {copy.kinds[job.kind]} · <span class={job.state === "failed" ? "text-destructive" : ""}>{detail}</span>
      </p>
    </div>
    {#if job.state === "running" || job.state === "waiting"}
      <Button variant="ghost" size="sm" onclick={() => jobs.cancel(job.id)}>{copy.cancel}</Button>
    {:else if job.state === "finished"}
      <Button variant="ghost" size="sm" onclick={open}>{copy.open}</Button>
    {:else if job.state === "failed" || job.state === "cancelled"}
      <Button variant="ghost" size="sm" onclick={() => jobs.retry(job.id)}>{copy.retry}</Button>
    {/if}
  </div>
  {#if job.state === "running"}<Progress value={percent} label={job.title} {tone} />{/if}
</li>
