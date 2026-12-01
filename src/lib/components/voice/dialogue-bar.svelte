<script lang="ts">
  import UsersIcon from "@lucide/svelte/icons/users";
  import Field from "#lib/components/shared/field.svelte";
  import VoiceButton from "#lib/components/voice/voice-button.svelte";
  import { AlertDialog } from "#lib/components/ui/alert-dialog/index.js";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  const copy = COPY.voice.speakers;
  const ready = $derived(!!speakers.setup && speakers.setup.voices.every((choice) => choice !== null));
</script>

{#if speakers.found}
  <div class="flex items-center gap-3 rounded-xl border bg-accent px-4 py-2 text-sm" role="status">
    <UsersIcon class="size-4 shrink-0 text-primary" />
    <span class="min-w-0 flex-1">{copy.detected(speakers.found.names.length)}</span>
    <Button size="sm" onclick={() => speakers.startSetup()}>{copy.setUp}</Button>
    <Button variant="ghost" size="sm" onclick={() => speakers.dismiss()}>{copy.dismiss}</Button>
  </div>
{/if}

<!-- Voices are never assigned silently: Set Up waits until every speaker has one. -->
<AlertDialog
  bind:open={() => speakers.setup !== null, (open: boolean) => !open && (speakers.setup = null)}
  title={copy.setUpTitle}
  description={copy.setUpDescription}
  confirm={copy.setUp}
  cancel={copy.cancel}
  tone="default"
  disabled={!ready}
  onconfirm={() => void speakers.finishSetup()}
>
  {#if speakers.setup}
    <div class="mt-3 flex max-h-80 flex-col gap-3 overflow-y-auto">
      {#each speakers.setup.dialogue.names as name, index (name)}
        <Field label={name}>
          <VoiceButton
            choice={speakers.setup.voices[index] ?? undefined}
            label={copy.voice(name)}
            onchoose={(choice: VoiceChoice) => {
              if (speakers.setup) speakers.setup.voices[index] = choice;
            }}
          />
        </Field>
      {/each}
    </div>
  {/if}
</AlertDialog>
