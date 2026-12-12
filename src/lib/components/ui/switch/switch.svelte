<script lang="ts">
  import { Switch as SwitchPrimitive } from "bits-ui";
  import { cn } from "#lib/utils.js";

  interface Props {
    checked: boolean;
    label: string;
    onchange: (checked: boolean) => void;
    /** For a switch whose card already names it. */
    hideLabel?: boolean;
    /** The smaller size, for the title bar. */
    size?: "default" | "sm";
    disabled?: boolean;
  }

  let { checked, label, onchange, hideLabel = false, size = "default", disabled }: Props = $props();
</script>

<label class={cn("flex shrink-0 items-center font-medium", size === "sm" ? "gap-2 text-xs text-muted-foreground" : "gap-2.5 text-sm")}>
  <span class={hideLabel ? "sr-only" : undefined}>{label}</span>
  <SwitchPrimitive.Root
    data-slot="switch"
    {checked}
    {disabled}
    onCheckedChange={onchange}
    aria-label={label}
    class={cn(
      "inline-flex items-center rounded-full bg-border p-0.5 transition-colors outline-none focus-visible:ring-3 focus-visible:ring-ring/40 disabled:opacity-60 data-[state=checked]:bg-primary",
      size === "sm" ? "h-5 w-8" : "h-6 w-10",
    )}
  >
    <SwitchPrimitive.Thumb
      class={cn(
        "rounded-full bg-card shadow-xs transition-transform",
        size === "sm" ? "size-4 data-[state=checked]:translate-x-3" : "size-5 data-[state=checked]:translate-x-4",
      )}
    />
  </SwitchPrimitive.Root>
</label>
