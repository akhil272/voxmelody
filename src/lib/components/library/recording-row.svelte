<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import DownloadIcon from "@lucide/svelte/icons/download";
  import PauseIcon from "@lucide/svelte/icons/pause";
  import PlayIcon from "@lucide/svelte/icons/play";
  import TrashIcon from "@lucide/svelte/icons/trash-2";
  import RecordingCover from "#lib/components/library/recording-cover.svelte";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Checkbox } from "#lib/components/ui/checkbox/index.js";
  import { COPY, RECORDING_UI } from "#lib/constants.js";
  import { player } from "#lib/library/player.svelte.js";
  import { library } from "#lib/library/store.svelte.js";
  import type { Recording } from "#lib/library/types.js";
  import { models } from "#lib/models/store.svelte.js";
  import { cn, formatDate, formatTime, recordingModel, takeName } from "#lib/utils.js";

  interface Props {
    recording: Recording;
    /** On the listening desk. */
    current: boolean;
    checked: boolean;
    /** `range` extends the selection from the last one checked. */
    oncheck: (checked: boolean, range: boolean) => void;
    ondelete: () => void;
  }

  let { recording, current, checked, oncheck, ondelete }: Props = $props();

  const copy = COPY.library;
  let range = false;

  const id = $derived(recording.id);
  const ui = $derived(RECORDING_UI[recording.kind]);
  const take = $derived(library.takes[id]);
  const model = $derived(recordingModel(models.catalog, recording));
  const playing = $derived(current && player.playing);
  const exported = $derived(library.exportedIds.includes(id));
  const project = $derived(recording.project ? library.projects[recording.project] : undefined);
  const detail = $derived([take && takeName(take.number), model].filter(Boolean).join(" · "));
</script>

<li
  class={cn(
    "group relative grid grid-cols-(--library-columns) items-center gap-3 border-b px-4 py-2 transition-colors last:border-b-0 hover:bg-muted/60",
    current && "bg-accent/50 hover:bg-accent/50",
    checked && "bg-accent hover:bg-accent",
  )}
  aria-current={current || undefined}
>
  {#if current}<span class="absolute inset-y-0 left-0 w-0.75 bg-primary" aria-hidden="true"></span>{/if}
  <span onclickcapture={(event: MouseEvent) => (range = event.shiftKey)} role="presentation">
    <Checkbox
      label={copy.selectOne(recording.title)}
      hideLabel
      bind:checked={() => checked, (next: boolean) => oncheck(next, range)}
    />
  </span>
  <div class="flex min-w-0 items-center gap-3">
    <button
      type="button"
      class="relative size-10 shrink-0 overflow-hidden rounded-md outline-none focus-visible:ring-3 focus-visible:ring-ring/40 disabled:opacity-50"
      aria-label={playing ? copy.pauseOne(recording.title) : copy.playOne(recording.title)}
      disabled={!recording.available}
      onclick={() => player.toggle(id)}
    >
      <RecordingCover {recording} class="size-full" />
      <span
        class={cn(
          "absolute inset-0 grid place-items-center bg-foreground/45 text-primary-foreground opacity-0 transition-opacity group-focus-within:opacity-100 group-hover:opacity-100 [&_svg]:size-4 [&_svg]:fill-current",
          playing && "opacity-100",
        )}
        aria-hidden="true"
      >
        {#if playing}<PauseIcon />{:else}<PlayIcon />{/if}
      </span>
    </button>
    <button
      type="button"
      class="flex min-w-0 flex-1 flex-col rounded-md py-1 text-left outline-none focus-visible:ring-3 focus-visible:ring-ring/40"
      title={recording.title}
      onclick={() => (player.selectedId = id)}
      ondblclick={() => recording.available && !player.playing && player.toggle(id)}
    >
      <span class="w-full truncate text-sm font-semibold">{recording.title}</span>
      {#if detail}<span class="w-full truncate text-xs text-muted-foreground">{detail}</span>{/if}
    </button>
    {#if project?.renderOutOfDate}<Badge tone="warning">{copy.outOfDate}</Badge>{/if}
    {#if recording.cloned}<Badge>{copy.cloned}</Badge>{:else if recording.designed}<Badge>{copy.designed}</Badge>{/if}
    {#if !recording.available}<Badge tone="warning">{copy.missing}</Badge>{/if}
  </div>
  <span class="flex items-center gap-2 text-xs text-muted-foreground">
    <span class={cn("size-1.5 rounded-full", ui.tone === "voice" ? "bg-primary" : "bg-secondary")} aria-hidden="true"></span>
    {ui.title}
  </span>
  <span class="text-xs text-muted-foreground tabular-nums">{formatTime(recording.durationMs / 1000)}</span>
  <span class="truncate text-xs text-muted-foreground tabular-nums">{formatDate(recording.createdMs)}</span>
  <div
    class={cn(
      "flex justify-end text-muted-foreground opacity-0 group-focus-within:opacity-100 group-hover:opacity-100",
      (current || exported) && "opacity-100",
    )}
  >
    {#if recording.available}
      <Button
        variant="ghost"
        size="icon"
        class="size-8"
        aria-label={copy.exportOne(recording.title)}
        title={exported ? COPY.clip.exported : copy.export}
        onclick={() => library.export(recording)}
      >
        {#if exported}<CircleCheckIcon class="text-success" />{:else}<DownloadIcon />{/if}
      </Button>
    {/if}
    <Button
      variant="ghost"
      size="icon"
      class="size-8 hover:text-destructive"
      aria-label={copy.deleteOne(recording.title)}
      title={copy.delete}
      onclick={ondelete}
    >
      <TrashIcon />
    </Button>
  </div>
</li>
