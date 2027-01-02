/** Where the caret is in an element's text, and whether text is selected; null when it is elsewhere. */
export function readCaret(element: HTMLElement) {
  const selection = getSelection();
  if (!selection?.rangeCount) return null;
  const range = selection.getRangeAt(0);
  if (!element.contains(range.startContainer)) return null;
  const before = document.createRange();
  before.setStart(element, 0);
  before.setEnd(range.startContainer, range.startOffset);
  return { offset: before.toString().length, collapsed: range.collapsed, length: range.toString().length };
}

/** Puts the caret into an element's text. */
export function placeCaret(element: HTMLElement, offset: number) {
  element.focus();
  const text = element.firstChild;
  const at = Math.min(offset, text?.textContent?.length ?? 0);
  getSelection()?.collapse(text ?? element, text ? at : 0);
}

/** The caret is on the first or last row of a text that wraps, so an arrow key leaves it. */
export function isOnEdge(element: HTMLElement, edge: "first" | "last") {
  const caret = getSelection()?.rangeCount ? getSelection()?.getRangeAt(0).getBoundingClientRect() : null;
  // An empty text has no caret position.
  if (!caret?.height) return true;
  const box = element.getBoundingClientRect();
  return edge === "first" ? caret.top - box.top < caret.height : box.bottom - caret.bottom < caret.height;
}

/** Shows a text the browser edits in place; it is only written when it differs, so typing keeps its caret. */
export function syncText(text: string) {
  return (element: HTMLElement) => {
    if (element.textContent !== text) element.textContent = text;
  };
}
