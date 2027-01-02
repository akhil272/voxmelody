<script lang="ts">
  import GripVerticalIcon from "@lucide/svelte/icons/grip-vertical";
  import { goto } from "$app/navigation";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Progress } from "#lib/components/ui/progress/index.js";
  import { COPY, ROUTES } from "#lib/constants.js";
  import { jobs } from "#lib/jobs/store.svelte.js";
  import { library } from "#lib/library/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { Job } from "#lib/jobs/types.js";
  import { formatTime, toPercent } from "#lib/utils.js";

  interface Ordering {
    /** Moves the job up (-1) or down (1). */
    onmove: (offset: number) => void;
    ondragstart: () => void;
    ondrop: () => void;
  }

  /** `ordering` makes a waiting job movable by dragging or with the arrow keys on its handle. */
  let { job, onopen, ordering }: { job: Job; onopen: () => void; ordering?: Ordering } = $props();

  function arrows(event: KeyboardEvent) {
    const offset = event.key === "ArrowUp" ? -1 : event.key === "ArrowDown" ? 1 : 0;
    if (!offset || !ordering) return;
    event.preventDefault();
    ordering.onmove(offset);
  }

  const copy = COPY.activity;
  const tone = $derived(job.kind === "music" || job.kind === "song" ? "music" : "voice");
  const percent = $derived(toPercent(job.progress, 1));
  const detail = $derived.by(() => {
    if (job.state === "running") return COPY.music.percent(percent);
    if (job.state === "waiting") return copy.queued;
    if (job.state === "finished" && job.result) return formatTime(job.result.durationMs / 1000);
    return copy.states[job.state];
  });

  /** A project's render opens the project and a transcript its text; anything else opens the Library. */
  async function open() {
    onopen();
    if (job.kind === "transcript" && job.result) {
      await transcribe.open(String(job.result.id));
      return goto(ROUTES.transcribe);
    }
    const project = library.recordings.find(({ id }) => id === job.result?.id)?.project;
    if (!project) return goto(ROUTES.library);
    await voice.openProject(project);
    await goto(ROUTES.voice);
  }
</script>

<li
  class="flex flex-col gap-2 py-3 first:pt-0 last:pb-0"
  draggable={ordering ? "true" : undefined}
  ondragstart={ordering?.ondragstart}
  ondragover={(event) => ordering && event.preventDefault()}
  ondrop={(event) => {
    if (!ordering) return;
    event.preventDefault();
    ordering.ondrop();
  }}
>
  <div class="flex items-center gap-3">
    {#if ordering}
      <button
        type="button"
        class="-ml-1 cursor-grab rounded text-muted-foreground hover:text-foreground focus-visible:ring-2 focus-visible:ring-ring focus-visible:outline-none"
        aria-label={copy.move(job.title || copy.kinds[job.kind])}
        title={copy.move(job.title || copy.kinds[job.kind])}
        onkeydown={arrows}
      >
        <GripVerticalIcon class="size-4" />
      </button>
    {/if}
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
