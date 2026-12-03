<script lang="ts">
  import { COPY } from "#lib/constants.js";
  import CheckIcon from "@lucide/svelte/icons/check";
  import FavouriteButton from "#lib/components/models/favourite-button.svelte";
  import SampleButton from "#lib/components/voice/sample-button.svelte";
  import { Badge } from "#lib/components/ui/badge/index.js";
  import { cn, describeVoice } from "#lib/utils.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  interface Props {
    id: string;
    choice: VoiceChoice;
    active: boolean;
    chosen: boolean;
    /** Shows the model, in Advanced or when another voice has the same name. */
    showModel: boolean;
    onchoose: () => void;
    onhover: () => void;
  }

  let { id, choice, active, chosen, showModel, onchoose, onhover }: Props = $props();
</script>

<div
  {id}
  role="option"
  tabindex="-1"
  aria-selected={chosen}
  class={cn(
    "flex cursor-pointer items-center gap-2 rounded-lg py-1 pr-1 pl-1 transition-colors",
    active && "bg-accent/60",
    chosen && "text-primary",
  )}
  onclick={onchoose}
  onkeydown={() => undefined}
  onpointermove={onhover}
>
  <SampleButton {choice} tabindex={-1} />
  <div class="flex min-w-0 flex-1 flex-col">
    <span class="flex items-center gap-1.5 truncate text-sm font-medium">
      {choice.voice.name}
      {#if chosen}<CheckIcon class="size-3.5 shrink-0" />{/if}
    </span>
    <span class="truncate text-xs text-muted-foreground">{describeVoice(choice)}</span>
  </div>
  {#if choice.expressive}<Badge tone="success">{COPY.voice.picker.expressive}</Badge>{/if}
  {#if showModel}<Badge>{choice.modelName}</Badge>{/if}
  {#if !choice.cloned}
    <!-- Only the star takes a click of its own; the row chooses the voice. -->
    <div role="presentation" onclick={(event) => event.stopPropagation()} onkeydown={() => undefined}>
      <FavouriteButton id={choice.key} tabindex={-1} />
    </div>
  {/if}
</div>
