<script lang="ts">
  import EarIcon from "@lucide/svelte/icons/ear";
  import { Button } from "#lib/components/ui/button/index.js";
  import { COPY } from "#lib/constants.js";
  import { listening } from "#lib/voice/listening.svelte.js";

  const copy = COPY.voice.check;
</script>

<!-- Offered once, after the first long render; nothing nags once it is answered. -->
{#if listening.offered}
  <div class="flex items-center gap-3 rounded-xl border bg-accent px-4 py-2 text-sm" role="status">
    <EarIcon class="size-4 shrink-0 text-primary" />
    <span class="min-w-0 flex-1">{copy.offer}</span>
    <Button size="sm" onclick={() => listening.get()}>{copy.get}</Button>
    <Button variant="ghost" size="sm" onclick={() => listening.dismiss()}>{copy.later}</Button>
  </div>
{/if}
