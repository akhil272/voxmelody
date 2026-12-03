<script lang="ts">
  import FileUpIcon from "@lucide/svelte/icons/file-up";
  import { Button } from "#lib/components/ui/button/index.js";
  import type { ButtonVariants } from "#lib/components/ui/button/variants.js";
  import { COPY } from "#lib/constants.js";
  import { importer } from "#lib/voice/importer.svelte.js";

  let { variant = "outline", size = "default" }: { variant?: ButtonVariants["variant"]; size?: ButtonVariants["size"] } =
    $props();
</script>

<Button {variant} {size} onclick={() => importer.pick()}>
  <FileUpIcon />
  {COPY.voice.importer.button}
</Button>
