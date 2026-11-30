<script lang="ts">
  import ChevronDownIcon from "@lucide/svelte/icons/chevron-down";
  import Field from "#lib/components/shared/field.svelte";
  import SampleButton from "#lib/components/voice/sample-button.svelte";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { describeVoice } from "#lib/utils.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  let { disabled }: { disabled?: boolean } = $props();

  const copy = COPY.voice;
  let open = $state(false);

  function choose(choice: VoiceChoice) {
    voice.choose(choice);
    open = false;
  }
</script>

<Field label={copy.voice}>
  <div class="flex items-center gap-1 rounded-lg border bg-card p-1">
    {#if voice.current}<SampleButton choice={voice.current} />{/if}
    <Popover bind:open>
      <PopoverTrigger
        {disabled}
        aria-label={copy.picker.choose}
        class="flex min-w-0 flex-1 items-center gap-2 rounded-md px-2 py-1 text-left transition-colors outline-none hover:bg-muted focus-visible:ring-3 focus-visible:ring-ring/40 disabled:pointer-events-none disabled:opacity-60"
      >
        <span class="flex min-w-0 flex-1 flex-col">
          <span class="truncate text-sm font-medium">{voice.current?.voice.name ?? copy.picker.choose}</span>
          {#if voice.current}
            <span class="truncate text-xs text-muted-foreground">{describeVoice(voice.current, true)}</span>
          {/if}
        </span>
        <ChevronDownIcon class="size-4 shrink-0 text-muted-foreground" />
      </PopoverTrigger>
      <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="end">
        <VoicePicker onchoose={choose} onclose={() => (open = false)} />
      </PopoverContent>
    </Popover>
  </div>
</Field>
