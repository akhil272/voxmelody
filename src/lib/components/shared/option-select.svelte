<script lang="ts">
  import { Select, SelectContent, SelectItem, SelectTrigger } from "#lib/components/ui/select/index.js";
  import { cn } from "#lib/utils.js";

  interface Props {
    label: string;
    value: string;
    options: { value: string; label: string }[];
    onchange: (value: string) => void;
    disabled?: boolean;
    /** The compact size, for a settings row. */
    size?: "sm" | "default";
    class?: string;
  }

  let { label, value, options, onchange, disabled, size = "default", class: className }: Props = $props();

  const selected = $derived(options.find((option) => option.value === value));
</script>

<Select type="single" {value} {disabled} items={options} onValueChange={onchange}>
  <SelectTrigger {size} class={cn("w-full", className)} aria-label={label}>
    <span class="min-w-0 truncate">{selected?.label}</span>
  </SelectTrigger>
  <SelectContent class="max-w-(--bits-select-anchor-width)">
    {#each options as option (option.value)}
      <SelectItem value={option.value} label={option.label} />
    {/each}
  </SelectContent>
</Select>
