<script lang="ts">
  import CaptionsIcon from "@lucide/svelte/icons/captions";
  import FileUpIcon from "@lucide/svelte/icons/file-up";
  import MicIcon from "@lucide/svelte/icons/mic";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY, RECENT_TRANSCRIPTS } from "#lib/constants.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { transcriptItem } from "#lib/utils.js";

  /** Opens the list of every transcript. */
  let { onall }: { onall: () => void } = $props();

  const copy = COPY.transcribe;
  const recent = $derived(transcribe.list.slice(0, RECENT_TRANSCRIPTS).map(transcriptItem));
</script>

<Card class="min-h-0 min-w-0 flex-1 gap-4 overflow-y-auto p-5 [scrollbar-width:thin]">
  <div class="flex min-h-64 flex-1 flex-col items-center justify-center gap-5 rounded-xl border border-dashed bg-muted/40 p-6 text-center">
    <span class="grid size-14 place-items-center rounded-full bg-accent text-primary"><CaptionsIcon class="size-6" /></span>
    <div>
      <h2 class="text-lg font-semibold">{copy.drop}</h2>
      <p class="mt-1 text-sm text-muted-foreground">{copy.dropHint}</p>
    </div>
    <div class="flex flex-wrap justify-center gap-2">
      <Button onclick={() => transcribe.choose()}>
        <FileUpIcon />
        {copy.choose}
      </Button>
      <Button variant="outline" onclick={() => transcribe.record()}>
        <MicIcon />
        {copy.record}
      </Button>
    </div>
    {#if transcribe.error}
      <p role="alert" class="text-sm text-destructive">{copy.errors[transcribe.error]}</p>
    {/if}
  </div>
  {#if recent.length > 0}
    <section class="flex flex-col gap-1" aria-label={copy.recent}>
      <div class="flex items-center justify-between px-2">
        <h3 class="font-sans text-xs font-medium tracking-normal text-muted-foreground">{copy.recent}</h3>
        {#if transcribe.list.length > recent.length}
          <Button variant="link" size="inline" onclick={onall}>{copy.showAll(transcribe.list.length)}</Button>
        {/if}
      </div>
      <ul>
        {#each recent as item (item.id)}
          <li>
            <button
              type="button"
              class="flex w-full items-center gap-4 rounded-lg px-2 py-2 text-left outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/40"
              onclick={() => transcribe.open(item.id)}
            >
              <span class="min-w-0 flex-1 truncate text-sm font-medium">{item.title}</span>
              <span class="shrink-0 text-xs text-muted-foreground tabular-nums">{item.detail}</span>
            </button>
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</Card>
