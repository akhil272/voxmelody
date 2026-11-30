<script lang="ts">
  import FileUpIcon from "@lucide/svelte/icons/file-up";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { ButtonVariants } from "#lib/components/ui/button/variants.js";
  import { COPY, IMPORT_TYPES } from "#lib/constants.js";
  import { importer } from "#lib/voice/importer.svelte.js";

  let { variant = "outline" }: { variant?: ButtonVariants["variant"] } = $props();

  let input = $state<HTMLInputElement | null>(null);

  function picked(event: Event) {
    const target = event.currentTarget as HTMLInputElement;
    const file = target.files?.[0];
    target.value = "";
    if (file) void importer.read(file);
  }
</script>

<Button {variant} onclick={() => input?.click()}>
  <FileUpIcon />
  {COPY.voice.importer.button}
</Button>
<input bind:this={input} type="file" accept={IMPORT_TYPES} class="hidden" onchange={picked} />
