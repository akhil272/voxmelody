<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { onActivityRequested } from "#lib/background/api.js";
  import ActivityList from "#lib/components/activity/activity-list.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { Progress } from "#lib/components/ui/progress/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import type { Job } from "#lib/jobs/types.js";
  import { isActiveJob, jobsProgress, toPercent } from "#lib/utils.js";

  interface Props {
    /** The render this studio is showing, if any. */
    job?: Job | null;
    /** Shown while the studio's own render runs. */
    label?: string;
    tone?: "voice" | "music";
  }

  let { job = null, label = "", tone = "voice" }: Props = $props();

  const copy = COPY.activity;
  let open = $state(false);
  const own = $derived(!!job && isActiveJob(job));
  const others = $derived(jobs.active.filter(({ id }) => id !== job?.id).length);
  const running = $derived(own || jobs.running.length > 0);
  const percent = $derived(toPercent(own && job ? job.progress : jobsProgress(jobs.running), 1));
  const status = $derived.by(() => {
    if (jobs.paused && jobs.running.length === 0 && job?.state !== "running") return copy.held(jobs.waiting.length);
    if (!own || !job) return copy.button(jobs.active.length);
    return job.state === "waiting" ? copy.queued : label;
  });
  const visible = $derived(own || jobs.active.length > 0 || jobs.stopped.length > 0 || open);

  onMount(() => {
    if (!isTauri()) return;
    const stop = onActivityRequested(() => (open = true));
    return () => void stop.then((unlisten) => unlisten());
  });

  // Renders stopped by quitting are offered once.
  $effect(() => {
    if (jobs.stopped.length > 0 && jobs.offerStopped()) open = true;
  });
</script>

{#if visible}
  <Card class="shrink-0 gap-2.5 py-3">
    <div class="flex items-center gap-3">
      <p class="min-w-0 flex-1 truncate text-sm" aria-live="polite">
        <span class="font-medium">{status}</span>
        {#if own && job?.title}<span class="text-muted-foreground"> · {job.title}</span>{/if}
      </p>
      {#if running}
        <span class="text-sm text-muted-foreground tabular-nums">{COPY.music.percent(percent)}</span>
      {/if}
      {#if own && job}
        <Button variant="outline" size="sm" onclick={() => jobs.cancel(job.id)}>{copy.cancel}</Button>
      {/if}
      <Popover bind:open>
        <PopoverTrigger>
          {#snippet child({ props })}
            <Button {...props} variant="ghost" size="sm">
              {own && others > 0 ? copy.more(others) : copy.title}
            </Button>
          {/snippet}
        </PopoverTrigger>
        <PopoverContent side="top" align="end" class="flex max-h-[60vh] flex-col gap-4 overflow-y-auto">
          <ActivityList onopen={() => (open = false)} />
        </PopoverContent>
      </Popover>
    </div>
    {#if running}<Progress value={percent} label={status} {tone} />{/if}
  </Card>
{/if}
