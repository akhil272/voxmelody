<script lang="ts">
  import CircleCheckIcon from "@lucide/svelte/icons/circle-check";
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import FileUpIcon from "@lucide/svelte/icons/file-up";
  import LoaderCircleIcon from "@lucide/svelte/icons/loader-circle";
  import PanelLeftCloseIcon from "@lucide/svelte/icons/panel-left-close";
  import PlusIcon from "@lucide/svelte/icons/plus";
  import TriangleAlertIcon from "@lucide/svelte/icons/triangle-alert";
  import MenuItem from "#lib/components/shared/menu-item.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import type { SentenceRange, SentenceState } from "#lib/projects/types.js";
  import { blockSentences, cn, countWords, formatTime, worstState } from "#lib/utils.js";
  import { chapters } from "#lib/voice/chapters.svelte.js";
  import { importer } from "#lib/voice/importer.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";

  interface Props {
    ranges: SentenceRange[];
    states: Record<number, SentenceState>;
    onhide: () => void;
    /** Asks for the chapter's title to be edited, where it is shown above its cards. */
    onrename: () => void;
  }

  let { ranges, states, onhide, onrename }: Props = $props();

  const copy = COPY.voice.chapters;
  let menu = $state<number | null>(null);
  let removing = $state<number | null>(null);
  const durations = $derived(new Map((voice.project?.sentences ?? []).map(({ id, durationMs }) => [id, durationMs])));
  // Each chapter's words, rendered length and the state of its audio.
  const rows = $derived(
    chapters.list.map((chapter) => {
      const parts = chapter.heading ? [chapter.heading, ...chapter.blocks] : chapter.blocks;
      const inside = parts.flatMap((block) => blockSentences(block, ranges));
      return {
        // Text before the first chapter is its opening; a script without chapters is one whole.
        name: chapter.title ?? (chapters.list.length > 1 ? copy.opening : copy.whole),
        titled: chapter.title !== null,
        words: chapter.blocks.reduce((total, { text }) => total + countWords(text), 0),
        seconds: inside.reduce((total, { id }) => total + (durations.get(id) ?? 0), 0) / 1000,
        state: inside.length > 0 ? worstState(inside.map(({ id }) => states[id] ?? "current")) : null,
        flagged: inside.some(({ id }) => voice.project?.sentences.find((sentence) => sentence.id === id)?.flag),
      };
    }),
  );

  function rename(index: number) {
    menu = null;
    chapters.select(index);
    onrename();
  }
</script>

<!-- Chapters of a long script: pick one to work on, add one, or bring a book in. -->
<aside class="flex w-56 shrink-0 flex-col overflow-hidden rounded-xl border bg-card" aria-label={copy.label}>
  <div class="flex items-center justify-between gap-2 border-b py-1.5 pr-1.5 pl-3">
    <span class="text-xs font-semibold tracking-wide text-muted-foreground uppercase">{copy.label} ({chapters.list.length})</span>
    <div class="flex items-center">
      <Button variant="ghost" size="icon" class="size-7" aria-label={copy.import} title={copy.import} onclick={() => importer.pick()}>
        <FileUpIcon />
      </Button>
      <Button variant="ghost" size="icon" class="size-7" aria-label={copy.add} title={copy.add} onclick={() => chapters.add()}>
        <PlusIcon />
      </Button>
      <Button variant="ghost" size="icon" class="size-7" aria-label={copy.hide} title={copy.hide} onclick={onhide}>
        <PanelLeftCloseIcon />
      </Button>
    </div>
  </div>
  <ol class="flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto p-2">
    {#each rows as row, index (index)}
      {@const active = index === chapters.active}
      <li class="group relative">
        <button
          type="button"
          class={cn(
            "flex w-full flex-col gap-1.5 rounded-xl border px-2.5 py-2 text-left transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/40",
            active ? "border-primary/30 bg-accent/60 shadow-xs" : "border-transparent hover:bg-muted",
          )}
          aria-current={active ? "true" : undefined}
          onclick={() => chapters.select(index)}
        >
          <span class="flex w-full items-start justify-between gap-2 pr-6">
            <span class={cn("line-clamp-2 text-xs font-medium", !row.titled && "text-muted-foreground")}>{row.name}</span>
            <span class="mt-0.5 shrink-0" title={row.state ? copy.states[row.state] || copy.ready : copy.notRendered}>
              {#if row.state === "rendering"}
                <LoaderCircleIcon class="size-3 animate-spin text-primary" />
              {:else if row.flagged}
                <TriangleAlertIcon class="size-3 text-warning" />
              {:else if row.state === "failed"}
                <span class="block size-2 rounded-full bg-destructive"></span>
              {:else if row.state === "outOfDate"}
                <span class="block size-2 rounded-full bg-warning"></span>
              {:else if row.seconds > 0}
                <CircleCheckIcon class="size-3 text-success" />
              {/if}
            </span>
          </span>
          <span class="flex w-full justify-between text-[0.6875rem] text-muted-foreground tabular-nums">
            <span>{copy.words(row.words)}</span>
            <span>{row.seconds > 0 ? formatTime(row.seconds) : ""}</span>
          </span>
        </button>
        <Popover open={menu === index} onOpenChange={(next) => (menu = next ? index : null)}>
          <PopoverTrigger>
            {#snippet child({ props })}
              <button
                {...props}
                type="button"
                class="absolute top-1.5 right-1.5 grid size-6 place-items-center rounded-md text-muted-foreground opacity-0 transition outline-none group-hover:opacity-100 hover:bg-card hover:text-foreground focus-visible:opacity-100 data-[state=open]:opacity-100"
                aria-label={copy.menu(row.name)}
              >
                <EllipsisIcon class="size-3.5" />
              </button>
            {/snippet}
          </PopoverTrigger>
          <PopoverContent class="w-44 p-1" align="start">
            <MenuItem onclick={() => rename(index)}>{copy.rename}</MenuItem>
            <MenuItem
              onclick={() => {
                menu = null;
                removing = index;
              }}
            >
              <span class="text-destructive">{copy.remove}</span>
            </MenuItem>
          </PopoverContent>
        </Popover>
      </li>
    {/each}
  </ol>
  <div class="border-t p-2">
    <button
      type="button"
      class="flex h-8 w-full items-center justify-center gap-1.5 rounded-lg border border-dashed text-xs font-medium text-muted-foreground transition-colors outline-none hover:border-primary/50 hover:bg-accent/50 hover:text-primary focus-visible:ring-3 focus-visible:ring-ring/40"
      onclick={() => chapters.add()}
    >
      <PlusIcon class="size-3.5" />
      {copy.add}
    </button>
  </div>
</aside>

<AlertDialog
  bind:open={() => removing !== null, (open: boolean) => !open && (removing = null)}
  title={copy.removeTitle(removing === null ? "" : (rows[removing]?.name ?? ""))}
  description={copy.removeDescription}
  confirm={copy.remove}
  cancel={copy.cancel}
  onconfirm={() => {
    if (removing !== null) void chapters.remove(removing);
    removing = null;
  }}
/>
