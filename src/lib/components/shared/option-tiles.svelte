<script lang="ts">
  import { ToggleGroup } from "bits-ui";
  import { cn } from "#lib/utils.js";

  interface Props {
    label: string;
    value: string;
    options: { value: string; label: string; hint?: string }[];
    onchange: (value: string) => void;
  }

  let { label, value, options, onchange }: Props = $props();
</script>

<!-- A few choices side by side, each visible at once, such as an export format. -->
<ToggleGroup.Root
  type="single"
  aria-label={label}
  bind:value={() => value, (next: string) => next && onchange(next)}
  class="grid gap-2"
  style="grid-template-columns: repeat({options.length}, minmax(0, 1fr))"
>
  {#each options as option (option.value)}
    <ToggleGroup.Item
      value={option.value}
      class={cn(
        "flex min-h-11 flex-col items-center justify-center rounded-xl border bg-card px-2 py-1.5 text-sm font-semibold transition-colors outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/40",
        "data-[state=on]:border-primary data-[state=on]:bg-accent data-[state=on]:text-accent-foreground",
      )}
    >
      {option.label}
      {#if option.hint}<span class="text-[0.6875rem] font-normal text-muted-foreground">{option.hint}</span>{/if}
    </ToggleGroup.Item>
  {/each}
</ToggleGroup.Root>
