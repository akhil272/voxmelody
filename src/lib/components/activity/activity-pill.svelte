<script lang="ts">
  import ActivityIcon from "@lucide/svelte/icons/activity";
  import PauseIcon from "@lucide/svelte/icons/pause";
  import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { onActivityRequested } from "#lib/background/api.js";
  import ActivityList from "#lib/components/activity/activity-list.svelte";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { cn, jobsProgress, toPercent } from "#lib/utils.js";

  const copy = COPY.activity;
  let open = $state(false);
  const percent = $derived(toPercent(jobsProgress(jobs.running), 1));
  // Sentence edits render as previews, so typing never makes this change.
  const status = $derived(
    jobs.stopped.length > 0
      ? "stopped"
      : jobs.paused && jobs.waiting.length > 0
        ? "paused"
        : jobs.running.length > 0
          ? "running"
          : jobs.waiting.length > 0
            ? "waiting"
            : "idle",
  );
  const label = $derived(
    status === "stopped"
      ? copy.pill.stopped(jobs.stopped.length)
      : status === "paused"
        ? copy.pill.paused(jobs.waiting.length)
        : status === "running"
          ? copy.pill.running(percent, jobs.active.length, jobs.active.every(({ kind }) => kind === "transcript"))
          : status === "waiting"
            ? copy.pill.waiting(jobs.waiting.length)
            : copy.title,
  );

  onMount(() => {
    if (!isTauri()) return;
    const stop = onActivityRequested(() => (open = true));
    return () => void stop.then((unlisten) => unlisten());
  });

  // Renders stopped by quitting are offered once, wherever the app opens.
  $effect(() => {
    if (jobs.stopped.length > 0 && jobs.offerStopped()) open = true;
  });
</script>

<!-- One quiet indicator for every page: what is rendering, what waits, and the activity list. -->
<Popover bind:open>
  <PopoverTrigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        aria-label={label}
        class={cn(
          "flex h-7 items-center gap-1.5 rounded-lg border px-2.5 text-xs font-medium tabular-nums transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/40",
          status === "idle" && "border-transparent text-muted-foreground hover:bg-muted hover:text-foreground",
          (status === "running" || status === "waiting") && "border-primary/20 bg-accent text-accent-foreground",
          (status === "paused" || status === "stopped") && "border-warning/30 bg-warning-muted text-warning",
        )}
      >
        {#if status === "paused"}
          <PauseIcon class="size-3.5" />
        {:else if status === "stopped"}
          <TriangleAlertIcon class="size-3.5" />
        {:else}
          <ActivityIcon class={cn("size-3.5", status === "running" && "animate-pulse text-primary")} />
        {/if}
        {label}
      </button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent align="end" class="flex max-h-[min(32rem,70vh)] w-96 flex-col gap-4 overflow-y-auto">
    <ActivityList onopen={() => (open = false)} />
  </PopoverContent>
</Popover>
