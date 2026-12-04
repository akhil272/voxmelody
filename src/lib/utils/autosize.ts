/** Grows a text box with its text, so a card is never cut off or scrolled inside. */
export function autosize(node: HTMLTextAreaElement) {
  const fit = () => {
    node.style.height = "auto";
    node.style.height = `${node.scrollHeight}px`;
  };
  fit();
  node.addEventListener("input", fit);
  const observer = new ResizeObserver(fit);
  observer.observe(node);
  return { destroy: () => (node.removeEventListener("input", fit), observer.disconnect()) };
}

/** Where in an element's text a click landed, counted in characters; null when it is not over text. */
export function textOffsetAt(element: HTMLElement, x: number, y: number): number | null {
  const range = document.caretRangeFromPoint?.(x, y);
  if (!range || !element.contains(range.startContainer)) return null;
  const before = document.createRange();
  before.setStart(element, 0);
  before.setEnd(range.startContainer, range.startOffset);
  return before.toString().length;
}
