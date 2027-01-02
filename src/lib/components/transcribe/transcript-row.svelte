<script lang="ts">
  import { COPY } from "#lib/constants.js";
  import type { TranscriptLine } from "#lib/transcribe/types.js";
  import { cn, formatTime, isOnEdge, readCaret, syncText } from "#lib/utils.js";

  interface Props {
    line: TranscriptLine;
    first: boolean;
    /** It is being said. */
    active: boolean;
    editable: boolean;
    /** For spelling and fonts. */
    language: string;
    onplay: () => void;
    ontype: (text: string) => void;
    onsplit: (before: string, after: string) => void;
    /** Joins this line to the one before, or the next one to this. */
    onmerge: (next: boolean) => void;
    /** Moves to the line before or after; false when there is none. */
    onstep: (by: -1 | 1) => boolean;
    onleave: () => void;
  }

  let { line, first, active, editable, language, onplay, ontype, onsplit, onmerge, onstep, onleave }: Props = $props();

  const copy = COPY.transcribe;
  const time = $derived(formatTime(line.startMs / 1000));
  let box = $state<HTMLElement | null>(null);

  function keydown(event: KeyboardEvent) {
    if (!box || event.isComposing) return;
    const caret = readCaret(box);
    if (!caret) return;
    const text = box.textContent ?? "";
    const { offset, collapsed, length } = caret;
    const atStart = collapsed && offset === 0;
    const atEnd = collapsed && offset === text.length;
    const run = {
      Enter: () => {
        onsplit(text.slice(0, offset), text.slice(offset + length));
        return true;
      },
      Backspace: () => {
        if (atStart && !first) onmerge(false);
        return atStart;
      },
      Delete: () => {
        if (atEnd) onmerge(true);
        return atEnd;
      },
      ArrowUp: () => !event.shiftKey && isOnEdge(event.currentTarget as HTMLElement, "first") && onstep(-1),
      ArrowDown: () => !event.shiftKey && isOnEdge(event.currentTarget as HTMLElement, "last") && onstep(1),
      ArrowLeft: () => !event.shiftKey && atStart && onstep(-1),
      ArrowRight: () => !event.shiftKey && atEnd && onstep(1),
    }[event.key];
    if (run?.()) event.preventDefault();
  }

  /** Pasted text goes on in the same line. */
  function paste(event: ClipboardEvent) {
    event.preventDefault();
    const text = event.clipboardData?.getData("text/plain").replace(/\s+/g, " ") ?? "";
    // Unlike changing the text directly, this can be undone.
    document.execCommand("insertText", false, text);
  }
</script>

<li class={cn("group flex gap-4 [contain-intrinsic-size:auto_2rem] [content-visibility:auto]", line.paragraph && !first && "pt-5")}>
  <button
    type="button"
    class={cn(
      "mt-0.5 h-6 w-14 shrink-0 rounded-md px-1.5 text-right text-xs font-medium tabular-nums transition-colors outline-none hover:bg-accent hover:text-primary focus-visible:ring-3 focus-visible:ring-ring/40",
      active ? "text-primary" : "text-muted-foreground",
    )}
    aria-label={copy.playFrom(time)}
    title={copy.playFrom(time)}
    onclick={onplay}
  >
    {time}
  </button>
  <div
    bind:this={box}
    {@attach syncText(line.text)}
    data-line={line.id}
    role="textbox"
    tabindex={editable ? 0 : -1}
    aria-label={copy.line(time)}
    aria-readonly={!editable}
    lang={language || undefined}
    dir="auto"
    contenteditable={editable ? "plaintext-only" : "false"}
    class={cn(
      "min-w-0 flex-1 rounded-md px-2 py-0.5 leading-relaxed whitespace-pre-wrap transition-colors outline-none select-text focus:bg-muted/70",
      active && "bg-accent/70",
    )}
    oninput={() => ontype(box?.textContent ?? "")}
    onkeydown={keydown}
    onpaste={paste}
    onblur={onleave}
  ></div>
</li>
