<script lang="ts">
  import EllipsisIcon from "@lucide/svelte/icons/ellipsis";
  import TitleEditor from "#lib/components/shared/title-editor.svelte";
  import VoiceButton from "#lib/components/voice/voice-button.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Popover, PopoverContent, PopoverTrigger } from "#lib/components/ui/popover/index.js";
  import { COPY, MAX_SPEAKER_NAME, SPEED_OPTIONS } from "#lib/constants.js";
  import type { Speaker } from "#lib/projects/types.js";
  import { cn, speakerChoice } from "#lib/utils.js";
  import { speakers } from "#lib/voice/speakers.svelte.js";
  import { voice } from "#lib/voice/store.svelte.js";
  import type { VoiceChoice } from "#lib/voice/types.js";

  let { speaker, onremove }: { speaker: Speaker; onremove: () => void } = $props();

  const copy = COPY.voice.speakers;
  let renaming = $state(false);
  let open = $state(false);
  const choice = $derived(speakerChoice(voice.choices, speaker));

  function setSpeed(speed: number | null) {
    open = false;
    void speakers.change(speaker.id, { speed });
  }
</script>

<div class="flex flex-col gap-1.5">
  <div class="flex min-w-0 items-center gap-2">
    <span class="size-2.5 shrink-0 rounded-full" style:background-color="var(--speaker-{speaker.colour})"></span>
    {#if renaming}
      <TitleEditor
        title={speaker.name}
        maxlength={MAX_SPEAKER_NAME}
        oncancel={() => (renaming = false)}
        onsave={(name: string) => {
          renaming = false;
          void speakers.change(speaker.id, { name });
        }}
      />
    {:else}
      <span class="min-w-0 flex-1 truncate text-sm font-medium">{speaker.name}</span>
      {#if speaker.speed}
        <span class="text-xs text-muted-foreground tabular-nums">{COPY.voice.speedValue(speaker.speed)}</span>
      {/if}
      <Popover bind:open>
        <PopoverTrigger>
          {#snippet child({ props })}
            <Button variant="ghost" size="icon" aria-label={copy.menu(speaker.name)} title={copy.menu(speaker.name)} {...props}>
              <EllipsisIcon />
            </Button>
          {/snippet}
        </PopoverTrigger>
        <PopoverContent class="w-48 p-1" align="end">
          <Button
            variant="ghost"
            size="sm"
            class="w-full justify-start"
            onclick={() => {
              open = false;
              renaming = true;
            }}
          >
            {copy.rename}
          </Button>
          <p class="px-2 pt-2 pb-1 text-xs text-muted-foreground">{copy.speed}</p>
          <Button
            variant="ghost"
            size="sm"
            class={cn("w-full justify-start", !speaker.speed && "text-primary")}
            onclick={() => setSpeed(null)}
          >
            {copy.projectSpeed}
          </Button>
          {#each SPEED_OPTIONS as speed (speed)}
            <Button
              variant="ghost"
              size="sm"
              class={cn("w-full justify-start tabular-nums", speaker.speed === speed && "text-primary")}
              onclick={() => setSpeed(speed)}
            >
              {COPY.voice.speedValue(speed)}
            </Button>
          {/each}
          <div class="mt-1 border-t pt-1">
            <Button
              variant="ghost"
              size="sm"
              class="w-full justify-start text-destructive"
              onclick={() => {
                open = false;
                onremove();
              }}
            >
              {copy.remove}
            </Button>
          </div>
        </PopoverContent>
      </Popover>
    {/if}
  </div>
  <VoiceButton
    {choice}
    label={copy.voice(speaker.name)}
    disabled={voice.previewing}
    onchoose={({ voice: picked }: VoiceChoice) => speakers.change(speaker.id, { model: picked.model, voice: picked.id })}
  />
</div>
