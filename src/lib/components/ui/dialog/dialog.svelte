<script lang="ts">
  import XIcon from "@lucide/svelte/icons/x";
  import { Dialog as Primitive } from "bits-ui";
  import type { Snippet } from "svelte";
  import { buttonVariants } from "#lib/components/ui/button/index.js";
  import { cn } from "#lib/utils.js";

  interface Props {
    open: boolean;
    title: string;
    description?: string;
    /** Labels the close button. */
    close: string;
    /** Without a confirm label the dialog has no footer, as when its choices are in the body. */
    confirm?: string;
    cancel?: string;
    onconfirm?: () => void;
    /** Another way to go ahead, shown before confirm. */
    secondary?: { label: string; onclick: () => void };
    /** Confirm waits until something in the dialog is done. */
    disabled?: boolean;
    size?: "md" | "lg";
    children?: Snippet;
  }

  let {
    open = $bindable(),
    title,
    description,
    close,
    confirm,
    cancel,
    onconfirm,
    secondary,
    disabled = false,
    size = "md",
    children,
  }: Props = $props();

  /** The action runs first: closing can clear what it needs, as a cancelled import does. */
  function run(action: (() => void) | undefined) {
    action?.();
    open = false;
  }
</script>

<!-- For forms and choices. The body scrolls and the buttons stay in view at any window size. -->
<Primitive.Root bind:open>
  <Primitive.Portal>
    <Primitive.Overlay
      class="fixed inset-0 z-50 bg-foreground/40 data-closed:animate-out data-closed:fade-out-0 data-open:animate-in data-open:fade-in-0"
    />
    <div class="pointer-events-none fixed inset-0 z-50 grid place-items-center p-4">
      <Primitive.Content
        data-slot="dialog"
        class={cn(
          "pointer-events-auto flex max-h-[calc(100vh-2rem)] w-full flex-col rounded-2xl border bg-card shadow-xl outline-none data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95",
          size === "lg" ? "max-w-2xl" : "max-w-md",
        )}
      >
        <div class="flex shrink-0 items-start justify-between gap-4 px-6 pt-5 pb-3">
          <div class="flex min-w-0 flex-col gap-1">
            <Primitive.Title class="font-heading text-lg font-semibold">{title}</Primitive.Title>
            {#if description}
              <Primitive.Description class="text-sm text-muted-foreground">{description}</Primitive.Description>
            {/if}
          </div>
          <Primitive.Close class={cn(buttonVariants({ variant: "ghost", size: "icon" }), "-mt-1 -mr-2 size-8")} aria-label={close}>
            <XIcon />
          </Primitive.Close>
        </div>
        <div class="min-h-0 flex-1 overflow-y-auto px-6 pb-5 [scrollbar-width:thin]">
          {@render children?.()}
        </div>
        {#if confirm}
          <div class="flex shrink-0 justify-end gap-2 border-t px-6 py-4">
            {#if cancel}
              <Primitive.Close class={buttonVariants({ variant: "outline" })}>{cancel}</Primitive.Close>
            {/if}
            {#if secondary}
              <button type="button" class={buttonVariants({ variant: "outline" })} onclick={() => run(secondary.onclick)}>
                {secondary.label}
              </button>
            {/if}
            <button type="button" class={buttonVariants()} {disabled} onclick={() => run(onconfirm)}>{confirm}</button>
          </div>
        {/if}
      </Primitive.Content>
    </div>
  </Primitive.Portal>
</Primitive.Root>
