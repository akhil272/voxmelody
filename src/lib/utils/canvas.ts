/**
 * Sizes a canvas to its box at the screen's pixel density, up to `maxRatio`, and returns its
 * context; null while the canvas has no size yet.
 */
export function fitCanvas(canvas: HTMLCanvasElement, maxRatio = Infinity) {
  const ratio = Math.min(maxRatio, window.devicePixelRatio || 1);
  const width = Math.round(canvas.clientWidth * ratio);
  const height = Math.round(canvas.clientHeight * ratio);
  if (!width || !height) return null;
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const context = canvas.getContext("2d");
  return context && { context, width, height, ratio };
}
