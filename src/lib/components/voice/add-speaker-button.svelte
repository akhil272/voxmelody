<script lang="ts">
  import UserPlusIcon from "@lucide/svelte/icons/user-plus";
  import VoicePicker from "#lib/components/voice/voice-picker.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY } from "#lib/constants.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  let open = $state(false);

  /** A speaker is never given a voice silently: the picker opens first. */
  function choose(choice: VoiceChoice) {
    open = false;
    void speakers.add(choice);
  }
</script>

<Popover bind:open>
  <PopoverTrigger>
    {#snippet child({ props })}
      <Button variant="outline" {...props}>
        <UserPlusIcon />
        {COPY.voice.speakers.add}
      </Button>
    {/snippet}
  </PopoverTrigger>
  <PopoverContent class="w-[420px] max-w-[calc(100vw-2rem)] p-0" align="end">
    <VoicePicker onchoose={choose} onclose={() => (open = false)} />
  </PopoverContent>
</Popover>
