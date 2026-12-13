<script lang="ts">
  import { isTauri } from "@tauri-apps/api/core";
  import { onMount } from "svelte";
  import { getAssistantCommand, type AssistantClient } from "#lib/assistant/api.js";
  import CopyButton from "#lib/components/shared/copy-button.svelte";
  import { Card } from "#lib/components/ui/card/index.js";
  import { COPY } from "#lib/constants.js";

  let { client }: { client: AssistantClient } = $props();

  let command = $state("");

  const copy = COPY.assistant;
  const details = $derived(copy.clients[client]);

  onMount(async () => {
    if (isTauri()) command = (await getAssistantCommand(client)) ?? "";
  });
</script>

<Card>
  <div class="flex items-center justify-between gap-4">
    <div class="min-w-0">
      <h3 class="font-semibold">{details.name}</h3>
      <p class="text-sm text-muted-foreground">{details.description}</p>
    </div>
    <CopyButton value={command} label={copy.copy} variant="outline" size="default" />
  </div>
  {#if command}<code class="rounded-md bg-muted px-3 py-2 text-xs break-all select-text">{command}</code>{/if}
</Card>
