<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { music } from "#lib/music/store.svelte.js";

  const copy = COPY.music;
</script>

<div class="flex flex-col gap-3">
  <Button variant="secondary" disabled={!music.ready} onclick={() => music.generate()}>{copy.generate}</Button>
  {#if music.error}
    <p role="alert" class="text-sm text-destructive">{copy.errors[music.error]}</p>
  {:else if !music.model}
    <p class="text-sm text-muted-foreground">{copy.unavailable[music.mode]}</p>
  {/if}
</div>
