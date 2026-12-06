<script lang="ts">
  import SparklesIcon from "@lucide/svelte/icons/sparkles";
  import ModelCard from "#lib/components/models/model-card.svelte";
  import AudioPlayer from "#lib/components/shared/audio-player.svelte";
  import { Button } from "#lib/components/ui/button/index.js";
  import { Segmented } from "#lib/components/ui/segmented/index.js";
  import { clones } from "#lib/clones/store.svelte.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";

  /** Clean up for a checked recording: offered when noise is heard, never applied on its own. */
  const copy = COPY.clones.cleanUp;
  const model = $derived(models.cleaner);
  const installed = $derived(!!model && models.isInstalled(model.id));
  const shown = $derived(clones.useCleaned && clones.cleaned ? clones.cleaned : clones.sample);
  const choices = [
    { value: "original", label: copy.original },
    { value: "cleaned", label: copy.cleaned },
  ];
</script>

{#if clones.cleaned}
  <div class="flex items-center gap-3">
    <Segmented
      label={copy.compare}
      value={clones.useCleaned ? "cleaned" : "original"}
      options={choices}
      onchange={(value: string) => (clones.useCleaned = value === "cleaned")}
    />
  </div>
  {#if shown}
    {#key shown.url}
      <AudioPlayer url={shown.url} peaks={shown.peaks} durationMs={shown.durationMs} />
    {/key}
  {/if}
{:else if clones.sample}
  {#key clones.sample.url}
    <AudioPlayer url={clones.sample.url} peaks={clones.sample.peaks} durationMs={clones.sample.durationMs} />
  {/key}
  {#if clones.sample.noisy && model}
    <div class="flex flex-col gap-3 rounded-lg border p-3">
      <div class="flex items-center justify-between gap-3">
        <p class="text-sm text-muted-foreground">{copy.noisy}</p>
        {#if installed}
          <Button variant="outline" disabled={clones.busy} onclick={() => clones.clean()}>
            <SparklesIcon />
            {clones.cleaning ? copy.cleaning : copy.button}
          </Button>
        {/if}
      </div>
      {#if !installed}<ModelCard {model} />{/if}
    </div>
  {/if}
{/if}
