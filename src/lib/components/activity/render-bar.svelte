<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Progress } from "#lib/components/ui/progress/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import type { Job } from "#lib/jobs/types.js";
  import { isActiveJob, toPercent } from "#lib/utils.js";

  interface Props {
    /** The render this studio is showing. Everything else is in Activity at the top of the window. */
    job: Job | null;
    /** Shown while the studio's own render runs. */
    label: string;
    tone?: "voice" | "music";
  }

  let { job, label, tone = "voice" }: Props = $props();

  const copy = COPY.activity;
  const percent = $derived(toPercent(job?.progress ?? 0, 1));
  const status = $derived(job?.state === "waiting" ? copy.queued : label);
</script>

{#if job && isActiveJob(job)}
  <Card class="shrink-0 gap-2.5 py-3">
    <div class="flex items-center gap-3">
      <p class="min-w-0 flex-1 truncate text-sm" aria-live="polite">
        <span class="font-medium">{status}</span>
        {#if job.title}<span class="text-muted-foreground"> · {job.title}</span>{/if}
      </p>
      {#if job.state === "running"}
        <span class="text-sm text-muted-foreground tabular-nums">{COPY.music.percent(percent)}</span>
      {/if}
      <Button variant="outline" size="sm" onclick={() => jobs.cancel(job.id)}>{copy.cancel}</Button>
    </div>
    {#if job.state === "running"}<Progress value={percent} label={status} {tone} />{/if}
  </Card>
{/if}
