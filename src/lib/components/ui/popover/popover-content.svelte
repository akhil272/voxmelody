<script lang="ts">
  import { Popover as PopoverPrimitive } from "bits-ui";
  import { cn, type WithoutChildrenOrChild } from "#lib/utils.js";
  import type { Snippet } from "svelte";

  let {
    ref = $bindable(null),
    class: className,
    sideOffset = 8,
    // Popovers stay below the window's title bar and inside its edges.
    collisionPadding = { top: 52, right: 8, bottom: 8, left: 8 },
    children,
    ...restProps
  }: WithoutChildrenOrChild<PopoverPrimitive.ContentProps> & { children?: Snippet } = $props();
</script>

<PopoverPrimitive.Portal>
  <PopoverPrimitive.Content
    bind:ref
    {sideOffset}
    {collisionPadding}
    data-slot="popover-content"
    class={cn(
      "z-50 w-80 origin-(--bits-popover-content-transform-origin) rounded-xl bg-popover p-4 text-popover-foreground shadow-lg ring-1 ring-border outline-none data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95",
      className,
    )}
    {...restProps}
  >
    {@render children?.()}
  </PopoverPrimitive.Content>
</PopoverPrimitive.Portal>
