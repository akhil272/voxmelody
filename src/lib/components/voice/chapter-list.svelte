<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import PanelLeftCloseIcon from "@lucide/svelte/icons/panel-left-close";
  import PanelLeftOpenIcon from "@lucide/svelte/icons/panel-left-open";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY, WIDE_LAYOUT } from "#lib/constants.js";
  import { cn, formatTime, type ChapterRow } from "#lib/utils.js";

  interface Props {
    rows: ChapterRow[];
    /** The chapter at the playhead. */
    current: ChapterRow | null;
    onjump: (sentence: number) => void;
  }

  let { rows, current, onjump }: Props = $props();
  const copy = COPY.voice.chapters;
  // A narrow window keeps the room for the script; the list is one click away.
  let open = $state(window.innerWidth >= WIDE_LAYOUT);
</script>

<!-- Long projects with headings get a narrow chapter list; it folds away to give the script room. -->
{#if open}
  <nav class="flex w-52 shrink-0 flex-col gap-2 overflow-hidden" aria-label={copy.label}>
    <div class="flex items-center justify-between gap-2">
      <h2 class="text-sm font-semibold">{copy.title(rows.length)}</h2>
      <Button variant="ghost" size="icon" class="size-7" aria-label={copy.hide} title={copy.hide} onclick={() => (open = false)}>
        <PanelLeftCloseIcon />
      </Button>
    </div>
    <ol class="-mx-1 flex min-h-0 flex-col gap-0.5 overflow-y-auto px-1 [scrollbar-width:thin]">
      {#each rows as row (row.first)}
        <li>
          <button
            type="button"
            class={cn(
              "flex w-full flex-col items-start gap-0.5 rounded-md px-2 py-1.5 text-left text-sm hover:bg-accent",
              current?.first === row.first && "bg-accent font-medium text-accent-foreground",
            )}
            aria-current={current?.first === row.first ? "true" : undefined}
            onclick={() => onjump(row.first)}
          >
            <span class="flex w-full items-center gap-2">
              <span class="min-w-0 flex-1 truncate">{row.title}</span>
              <!-- The chapter's audio at a glance; the words say it for screen readers. -->
              <span class="shrink-0" title={copy.states[row.state] || copy.ready}>
                {#if row.state === "rendering"}
                  <LoaderCircleIcon class="size-3.5 animate-spin text-primary" />
                {:else if row.state === "failed"}
                  <span class="block size-2 rounded-full bg-destructive"></span>
                {:else if row.state === "outOfDate"}
                  <span class="block size-2 rounded-full bg-warning"></span>
                {:else if row.seconds > 0}
                  <CircleCheckIcon class="size-3.5 text-success" />
                {/if}
              </span>
            </span>
            <span class="text-xs text-muted-foreground tabular-nums">
              {row.seconds > 0 ? formatTime(row.seconds) : copy.notRendered}
              <span class="sr-only">{copy.states[row.state]}</span>
            </span>
          </button>
        </li>
      {/each}
    </ol>
  </nav>
{:else}
  <Button variant="ghost" size="icon" class="size-7 shrink-0" aria-label={copy.show} title={copy.show} onclick={() => (open = true)}>
    <PanelLeftOpenIcon />
  </Button>
{/if}
