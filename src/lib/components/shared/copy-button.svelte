<script lang="ts">
  import { Button } from "#lib/components/ui/button/index.js";
  import type { ButtonVariants } from "#lib/components/ui/button/variants.js";
  import { COPY, EXPORT_NOTICE_MS } from "#lib/constants.js";

  interface Props {
    /** The text, or where to get it once it is asked for. */
    value: string | (() => Promise<string>);
    label: string;
    variant?: ButtonVariants["variant"];
    size?: ButtonVariants["size"];
    disabled?: boolean;
  }

  let { value, label, variant = "link", size = "inline", disabled = false }: Props = $props();

  let copied = $state(false);

  async function copy() {
    await navigator.clipboard.writeText(typeof value === "string" ? value : await value());
    copied = true;
    setTimeout(() => (copied = false), EXPORT_NOTICE_MS);
  }
</script>

<Button {variant} {size} disabled={disabled || !value} onclick={copy}>{copied ? COPY.models.copied : label}</Button>
