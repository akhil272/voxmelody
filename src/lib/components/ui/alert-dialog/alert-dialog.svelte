<script lang="ts">
  import { AlertDialog as Primitive } from "bits-ui";
  import type { Snippet } from "svelte";
  import { buttonVariants } from "#lib/components/ui/button/index.js";
  import { cn } from "#lib/utils.js";

  interface Props {
    open: boolean;
    title: string;
    description: string;
    confirm: string;
    cancel: string;
    onconfirm: () => void;
    /** Runs when the cancel button is chosen, not when the dialog is dismissed. */
    oncancel?: () => void;
    /** Destructive for actions that remove something. */
    tone?: "destructive" | "default";
    /** Another way to go ahead, shown before confirm. */
    secondary?: { label: string; onclick: () => void };
    /** Confirm waits until something in the dialog is done. */
    disabled?: boolean;
    children?: Snippet;
  }

  let {
    open = $bindable(),
    title,
    description,
    confirm,
    cancel,
    onconfirm,
    oncancel,
    tone = "destructive",
    secondary,
    disabled = false,
    children,
  }: Props = $props();
</script>

<!-- For confirmations. Its height is capped so the buttons stay in view in a small window. -->
<Primitive.Root bind:open>
  <Primitive.Portal>
    <Primitive.Overlay
      class="fixed inset-0 z-50 bg-foreground/40 data-closed:animate-out data-closed:fade-out-0 data-open:animate-in data-open:fade-in-0"
    />
    <div class="pointer-events-none fixed inset-0 z-50 grid place-items-center p-4">
      <Primitive.Content
        data-slot="alert-dialog"
        class={cn(
          "pointer-events-auto flex max-h-[calc(100vh-2rem)] w-full flex-col gap-2 rounded-2xl border bg-card p-6 shadow-xl outline-none data-closed:animate-out data-closed:fade-out-0 data-closed:zoom-out-95 data-open:animate-in data-open:fade-in-0 data-open:zoom-in-95",
          secondary ? "max-w-md" : "max-w-sm",
        )}
      >
        <Primitive.Title class="shrink-0 font-heading text-lg font-semibold">{title}</Primitive.Title>
        <Primitive.Description class="shrink-0 text-sm text-muted-foreground">{description}</Primitive.Description>
        {#if children}<div class="min-h-0 overflow-y-auto [scrollbar-width:thin]">{@render children()}</div>{/if}
        <div class="mt-4 flex shrink-0 justify-end gap-2">
          <Primitive.Cancel class={buttonVariants({ variant: "outline" })} onclick={oncancel}>{cancel}</Primitive.Cancel>
          {#if secondary}
            <Primitive.Action class={buttonVariants({ variant: "outline" })} onclick={secondary.onclick}>
              {secondary.label}
            </Primitive.Action>
          {/if}
          <Primitive.Action class={buttonVariants({ variant: tone })} {disabled} onclick={onconfirm}>
            {confirm}
          </Primitive.Action>
        </div>
      </Primitive.Content>
    </div>
  </Primitive.Portal>
</Primitive.Root>
