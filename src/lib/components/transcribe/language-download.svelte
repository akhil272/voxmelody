<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import { Progress } from "#lib/components/ui/progress/index.js";
  import { COPY } from "#lib/constants.js";
  import { models } from "#lib/models/store.svelte.js";
  import type { ModelInfo } from "#lib/models/types.js";
  import { formatBytes, toPercent } from "#lib/utils.js";

  interface Props {
    pack: ModelInfo;
    /** The language that needs it. */
    name: string;
    onget: () => void;
  }

  let { pack, name, onget }: Props = $props();

  const copy = COPY.transcribe.languages;
  const status = $derived(models.packs[pack.id]);
</script>

<!-- A language whose files are not here yet. -->
<div class="flex flex-col gap-2 rounded-lg bg-muted p-3 text-left text-sm">
  <div class="flex items-center justify-between gap-3">
    <span class="min-w-0 truncate tabular-nums">{copy.get(name, formatBytes(status?.downloadBytes ?? 0))}</span>
    {#if status?.state !== "downloading"}
      <Button size="sm" onclick={onget}>{status?.error ? COPY.models.retry : copy.download}</Button>
    {/if}
  </div>
  {#if status?.state === "downloading"}
    <Progress value={toPercent(status.downloadedBytes, status.totalBytes)} label={name} />
  {/if}
  {#if status?.error}<p role="alert" class="text-destructive">{COPY.models.errors[status.error]}</p>{/if}
</div>
