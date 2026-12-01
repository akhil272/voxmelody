<script lang="ts">
  import Field from "#lib/components/shared/field.svelte";
  import VoiceButton from "#lib/components/voice/voice-button.svelte";
  import { COPY } from "#lib/constants.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  let { disabled }: { disabled?: boolean } = $props();
</script>

<Field label={COPY.voice.voice}>
  <VoiceButton choice={voice.current} {disabled} onchoose={(choice: VoiceChoice) => voice.choose(choice)} />
</Field>
