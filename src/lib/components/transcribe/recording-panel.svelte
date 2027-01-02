<script lang="ts">
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import { transcribe } from "#lib/transcribe/store.svelte.js";
  import { followEnd } from "#lib/utils.js";

  const copy = COPY.transcribe.recorder;
  const language = $derived(transcribe.settings.language);
  /** Some models write only once the recording is complete. */
  const live = $derived(
    models.installed(
      "transcribe",
      (model) => !!model.transcribe?.live && (!language || model.languages.includes(language)),
    ).length > 0,
  );
</script>

<Card class="min-h-0 min-w-0 flex-1 gap-0 p-0">
  <div class="min-h-0 flex-1 overflow-y-auto px-8 py-6 [scrollbar-width:thin]" {@attach followEnd}>
    {#if transcribe.heard.text || transcribe.heard.partial}
      <p class="text-lg leading-relaxed whitespace-pre-wrap select-text" dir="auto" aria-live="polite">
        {transcribe.heard.text}<span class="text-muted-foreground">{transcribe.heard.partial}</span>
      </p>
    {:else}
      <p class="text-lg text-muted-foreground">
        {transcribe.recording === "starting" ? copy.starting : live ? copy.listening : copy.noLiveText}
      </p>
    {/if}
  </div>
</Card>
