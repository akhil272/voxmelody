/** Closer than this to the end still counts as reading along, in pixels. */
const NEAR = 80;

/** Keeps a scrolled box at its end while text is added, unless someone scrolled up to read. */
export function followEnd(node: HTMLElement) {
  let following = true;
  const scrolled = () => (following = node.scrollHeight - node.scrollTop - node.clientHeight < NEAR);
  const observer = new MutationObserver(() => following && node.scrollTo({ top: node.scrollHeight }));
  node.addEventListener("scroll", scrolled, { passive: true });
  observer.observe(node, { childList: true, characterData: true, subtree: true });
  return () => {
    node.removeEventListener("scroll", scrolled);
    observer.disconnect();
  };
}
