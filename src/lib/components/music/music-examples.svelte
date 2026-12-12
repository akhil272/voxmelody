<script lang="ts">
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";
  import type { MusicExample } from "#lib/music/types.js";
  import { modelName } from "#lib/utils.js";

  /** Adds a phrase at the cursor in the description. */
  let { onadd }: { onadd: (phrase: string) => void } = $props();

  const copy = COPY.music;
  let open = $state(false);

  const guide = $derived(music.guide);
  const starters = $derived(music.starters);
  const name = $derived(music.model ? modelName(music.model) : "");

  function start(example: MusicExample) {
    open = false;
    music.useExample(example);
  }

  function add(phrase: string) {
    open = false;
    onadd(phrase);
  }
</script>

<Popover bind:open>
  <PopoverTrigger>
    {#snippet child({ props })}
      <Button {...props} variant="ghost" size="sm" class="-mr-2 text-secondary hover:text-secondary-hover">
        <SparklesIcon />
        {copy.examples}
      </Button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent class="flex max-h-(--bits-popover-content-available-height) w-[26rem] flex-col gap-3 overflow-y-auto p-3" align="end">
    <div class="flex flex-col gap-0.5 px-1">
      <p class="text-sm font-semibold">{copy.examplesFor(name)}</p>
      <p class="text-xs text-muted-foreground">{guide.tip}</p>
    </div>
    {#if starters.length}
      <section class="flex flex-col gap-1" aria-label={copy.startFrom}>
        <p class="px-1 text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">{copy.startFrom}</p>
        {#each starters as example (example.label)}
          <button
            type="button"
            class="flex flex-col gap-0.5 rounded-lg border border-transparent px-2.5 py-2 text-left transition-colors outline-none hover:border-border hover:bg-muted/60 focus-visible:ring-3 focus-visible:ring-ring/40"
            onclick={() => start(example)}
          >
            <span class="flex items-center gap-2 text-sm font-medium">
              {example.label}
              {#if example.bpm && music.features?.tempo}
                <span class="rounded-sm bg-accent px-1.5 text-[0.625rem] font-semibold text-secondary tabular-nums">
                  {copy.bpm(example.bpm)}
                </span>
              {/if}
            </span>
            <span class="line-clamp-2 text-xs text-muted-foreground">{example.prompt}</span>
          </button>
        {/each}
      </section>
    {/if}
    <section class="flex flex-col gap-2 border-t px-1 pt-3" aria-label={copy.addDetail}>
      <p class="text-[0.625rem] font-semibold tracking-[0.14em] text-muted-foreground uppercase">{copy.addDetail}</p>
      {#each guide.details as group (group.label)}
        <div class="flex flex-col gap-1">
          <span class="text-xs font-medium">{group.label}</span>
          <div class="flex flex-wrap gap-1">
            {#each group.items as phrase (phrase)}
              <button
                type="button"
                class="rounded-full border bg-card px-2.5 py-1 text-xs transition-colors outline-none hover:border-secondary/40 hover:bg-accent hover:text-secondary focus-visible:ring-3 focus-visible:ring-ring/40"
                onclick={() => add(phrase)}
              >
                + {phrase}
              </button>
            {/each}
          </div>
        </div>
      {/each}
    </section>
  </PopoverContent>
</Popover>
