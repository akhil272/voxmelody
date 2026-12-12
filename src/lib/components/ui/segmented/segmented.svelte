<script lang="ts">
  import { ToggleGroup } from "bits-ui";

  interface Props {
    label: string;
    value: string;
    /** `badge` counts something waiting behind an option, such as sentences to check. */
    options: { value: string; label: string; badge?: number }[];
    onchange: (value: string) => void;
    disabled?: boolean;
  }

  let { label, value, options, onchange, disabled }: Props = $props();
</script>

<!-- Pressing the chosen option again reports nothing, which would leave none chosen. -->
<ToggleGroup.Root
  type="single"
  data-slot="segmented"
  aria-label={label}
  {disabled}
  bind:value={() => value, (next: string) => next && onchange(next)}
  class="inline-flex w-fit gap-1 rounded-md bg-muted p-1"
>
  {#each options as option (option.value)}
    <ToggleGroup.Item
      value={option.value}
      class="inline-flex h-8 items-center justify-center rounded-sm px-3 text-sm whitespace-nowrap font-medium text-muted-foreground transition-colors outline-none hover:text-foreground focus-visible:ring-3 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-60 data-[state=on]:bg-card data-[state=on]:text-secondary data-[state=on]:shadow-xs"
    >
      {option.label}
      {#if option.badge}
        <span class="ml-1.5 inline-grid min-w-4 place-items-center rounded-full bg-warning px-1 text-[0.625rem] leading-4 font-semibold text-primary-foreground tabular-nums">
          {option.badge}
        </span>
      {/if}
    </ToggleGroup.Item>
  {/each}
</ToggleGroup.Root>
