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

<Primitive.Root bind:open>
  <Primitive.Portal>
    <Primitive.Overlay class="fixed inset-0 z-50 bg-foreground/40" />
    <Primitive.Content
      data-slot="alert-dialog"
      class={cn(
        "fixed top-1/2 left-1/2 z-50 flex w-full -translate-x-1/2 -translate-y-1/2 flex-col gap-2 rounded-xl border bg-card p-6 shadow-lg outline-none",
        secondary ? "max-w-md" : "max-w-sm",
      )}
    >
      <Primitive.Title class="font-heading text-lg font-semibold">{title}</Primitive.Title>
      <Primitive.Description class="text-sm text-muted-foreground">{description}</Primitive.Description>
      {@render children?.()}
      <div class="mt-4 flex justify-end gap-2">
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
  </Primitive.Portal>
</Primitive.Root>
