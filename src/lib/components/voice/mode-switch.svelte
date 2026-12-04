<script lang="ts">
  import LayersIcon from "@lucide/svelte/icons/layers";
  import ZapIcon from "@lucide/svelte/icons/zap";
  import { ToggleGroup } from "bits-ui";
  import { COPY } from "#lib/constants.js";
  import type { ProjectMode } from "#lib/projects/types.js";
  import { voice } from "#lib/voice/store.svelte.js";

  const OPTIONS = [
    { value: "quick", icon: ZapIcon },
    { value: "studio", icon: LayersIcon },
  ] as const;
</script>

<!-- The same project either way: Quick Voice keeps only the script, a voice and Generate. -->
<ToggleGroup.Root
  type="single"
  aria-label={COPY.voice.modeLabel}
  bind:value={() => voice.mode, (next: string) => next && void voice.setMode(next as ProjectMode)}
  class="flex items-center gap-0.5 rounded-lg border bg-muted p-0.5"
>
  {#each OPTIONS as { value, icon: Icon } (value)}
    <ToggleGroup.Item
      {value}
      class="flex h-6 items-center gap-1.5 rounded-md px-3 text-xs font-medium text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/40 data-[state=on]:bg-card data-[state=on]:text-foreground data-[state=on]:shadow-xs"
    >
      <Icon class="size-3.5 text-primary" />
      {COPY.voice.modes[value]}
    </ToggleGroup.Item>
  {/each}
</ToggleGroup.Root>
