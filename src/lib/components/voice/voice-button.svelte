<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import SampleButton from "#lib/components/voice/sample-button.svelte";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { describeVoice } from "#lib/utils.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  interface Props {
    /** The chosen voice; none shows Choose voice. */
    choice: VoiceChoice | undefined;
    onchoose: (choice: VoiceChoice) => void;
    /** Names the button for screen readers. */
    label?: string;
    disabled?: boolean;
  }

  let { choice, onchoose, label = COPY.voice.picker.choose, disabled }: Props = $props();

  let open = $state(false);

  function choose(next: VoiceChoice) {
    onchoose(next);
    open = false;
  }
</script>

<div class="flex min-w-0 items-center gap-1 rounded-lg border bg-card p-1">
  {#if choice}<SampleButton {choice} />{/if}
  <Popover bind:open>
    <PopoverTrigger
      {disabled}
      aria-label={label}
      class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1 text-left transition-colors outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-60"
    >
      <span class="flex min-w-0 flex-1 flex-col">
        <span class="truncate text-sm font-medium">{choice?.voice.name ?? COPY.voice.picker.choose}</span>
        {#if choice}
          <span class="truncate text-xs text-muted-foreground">{describeVoice(choice, true)}</span>
        {/if}
      </span>
      <ChevronDownIcon class="size-4 shrink-0 text-muted-foreground" />
    </PopoverTrigger>
    <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="end">
      <VoicePicker onchoose={choose} onclose={() => (open = false)} />
    </PopoverContent>
  </Popover>
</div>
