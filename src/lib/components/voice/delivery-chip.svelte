<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import DeliveryForm from "#lib/components/voice/delivery-form.svelte";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import type { Delivery } from "#lib/projects/types.js";
  import { cn, deliveryLabel, deliveryTint } from "#lib/utils.js";

  interface Props {
    /** The sentences it changes. */
    ids: number[];
    /** How they are said; null offers to add a delivery. */
    delivery: Delivery | null;
    /** The first words it covers, when the passage has other sentences too. */
    excerpt?: string;
    /** Open, or pointed at, so the passage can show which sentences it covers. */
    onpoint: (active: boolean) => void;
  }

  let { ids, delivery, excerpt, onpoint }: Props = $props();

  const copy = COPY.voice.delivery;
  let open = $state(false);
  const label = $derived(delivery ? deliveryLabel(delivery) : copy.button);

  function setOpen(next: boolean) {
    open = next;
    onpoint(next);
  }
</script>

<Popover bind:open={() => open, setOpen}>
  <PopoverTrigger>
    {#snippet child({ props })}
      <button
        {...props}
        type="button"
        class={cn(
          "flex h-6 max-w-64 items-center gap-1 rounded-full px-2 text-xs font-medium transition-colors outline-none hover:brightness-95 focus-visible:ring-3 focus-visible:ring-ring/40",
          !delivery && "border border-dashed text-muted-foreground hover:text-foreground",
        )}
        style={delivery ? `color: var(--color-foreground); background-color: ${deliveryTint(delivery, true)}` : undefined}
        aria-label={delivery ? copy.change(label, excerpt) : copy.add}
        title={delivery?.instruction ?? (delivery ? copy.change(label, excerpt) : copy.add)}
        onmouseenter={() => onpoint(true)}
        onmouseleave={() => onpoint(open)}
      >
        <SparklesIcon class="size-3 shrink-0" />
        <span class="shrink-0">{label}</span>
        {#if excerpt}<span class="truncate font-normal text-muted-foreground">“{excerpt}”</span>{/if}
        <ChevronDownIcon class="size-3 shrink-0" />
      </button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent class="w-96 p-4" align="start">
    <DeliveryForm {ids} onclose={() => setOpen(false)} />
  </PopoverContent>
</Popover>
