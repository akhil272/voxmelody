import {
  SLEEVE_GRAIN,
  SLEEVE_PALETTES,
  SLEEVE_TEMPLATES,
  SLEEVE_UNITS,
  type SleevePalette,
  type SleeveTemplate,
} from "#lib/constants/music-art.js";
import { artSeed } from "./voice-art.js";

const TAU = Math.PI * 2;
const U = SLEEVE_UNITS;
const MAX_RATIO = 2;

type Random = () => number;
type Draw = (context: CanvasRenderingContext2D, palette: SleevePalette, random: Random) => void;

export interface SleeveDesign {
  template: SleeveTemplate;
  palette: SleevePalette;
  seed: number;
}

/** Seeded numbers from 0 to 1: the same seed always draws the same sleeve. */
function seeded(seed: number): Random {
  let state = seed >>> 0;
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let value = state;
    value = Math.imul(value ^ (value >>> 15), value | 1);
    value ^= value + Math.imul(value ^ (value >>> 7), value | 61);
    return ((value ^ (value >>> 14)) >>> 0) / 4294967296;
  };
}

function pick<T>(items: readonly T[], random: Random): T {
  return items[Math.floor(random() * items.length) % items.length];
}

/** The template, palette and composition a session's id chooses. */
export function sleeveDesign(id: string): SleeveDesign {
  const seed = Math.floor(artSeed(id) * 0xffffffff) >>> 0;
  const random = seeded(seed);
  return { template: pick(SLEEVE_TEMPLATES, random), palette: pick(SLEEVE_PALETTES, random), seed };
}

function fillSky(context: CanvasRenderingContext2D, palette: SleevePalette) {
  const sky = context.createLinearGradient(0, 0, U - 5, U - 30);
  sky.addColorStop(0, palette.sky[0]);
  sky.addColorStop(0.46, palette.sky[1]);
  sky.addColorStop(1, palette.sky[2]);
  context.fillStyle = sky;
  context.fillRect(0, 0, U, U);
}

function drawSun(context: CanvasRenderingContext2D, palette: SleevePalette, x: number, y: number, radius: number) {
  const disc = context.createLinearGradient(0, y - radius, 0, y + radius);
  disc.addColorStop(0, palette.sun[0]);
  disc.addColorStop(1, palette.sun[1]);
  context.fillStyle = disc;
  context.beginPath();
  context.arc(x, y, radius, 0, TAU);
  context.fill();
}

/** A ramp colour for a layer out of `count`, farthest first. */
function rampAt(palette: SleevePalette, layer: number, count: number) {
  return palette.ramp[Math.round((layer * (palette.ramp.length - 1)) / Math.max(1, count - 1))];
}

/** Mountain ridges under a low sun, each etched with contour lines. */
const contours: Draw = (context, palette, random) => {
  fillSky(context, palette);
  drawSun(context, palette, 60 + random() * 130, 48 + random() * 42, 26 + random() * 16);
  const layers = 6 + Math.floor(random() * 2);
  const phase = random() * 2;
  const start = 90 + random() * 14;
  const spacing = 105 / layers;
  for (let layer = 0; layer < layers; layer += 1) {
    const base = start + layer * spacing;
    const amplitude = 10 + layer * 2.3;
    const shift = phase + layer * 0.63;
    const ridge = (x: number) =>
      base +
      amplitude * Math.sin(x / 58 + shift) +
      12 * Math.sin(x / 33 + shift * 1.23) +
      5 * Math.cos(x / 16 + shift * 0.83) +
      2 * Math.sin(x / 7 + shift);
    context.beginPath();
    context.moveTo(-2, U + 5);
    for (let x = -2; x <= U + 2; x += 2) context.lineTo(x, ridge(x));
    context.lineTo(U + 2, U + 5);
    context.closePath();
    context.fillStyle = rampAt(palette, layer, layers);
    context.fill();
    context.save();
    context.clip();
    context.strokeStyle = palette.line;
    context.lineWidth = 0.65;
    for (let line = 0; line < 32; line += 1) {
      context.beginPath();
      for (let x = -2; x <= U + 2; x += 3) {
        const y = ridge(x) + line * 2.75 + 0.8 * Math.sin(x / 9 + line * 0.2);
        if (x === -2) context.moveTo(x, y);
        else context.lineTo(x, y);
      }
      context.stroke();
    }
    context.restore();
  }
};

/** Ribbons of colour that fold over each other, drawn in fine lines. */
const waves: Draw = (context, palette, random) => {
  const ground = context.createLinearGradient(0, 0, 0, U);
  ground.addColorStop(0, palette.sky[1]);
  ground.addColorStop(1, palette.ramp[6]);
  context.fillStyle = ground;
  context.fillRect(0, 0, U, U);
  if (random() > 0.35) drawSun(context, palette, 40 + random() * 160, 34 + random() * 30, 14 + random() * 12);
  const bands = 7 + Math.floor(random() * 3);
  const frequency = 0.8 + random() * 1.2;
  const tilt = (random() - 0.5) * 50;
  const phase = random() * TAU;
  for (let band = 0; band < bands; band += 1) {
    const t = band / (bands - 1);
    const middle = 60 + t * 165;
    const shift = phase + band * (0.55 + random() * 0.3);
    const thickness = 20 + random() * 16;
    const top = (x: number) =>
      middle + 22 * Math.sin((x / U) * TAU * frequency + shift) + tilt * (x / U - 0.5) + 6 * Math.sin(x / 21 + band);
    const bottom = (x: number) => top(x) + thickness * (0.55 + 0.45 * Math.sin((x / U) * TAU * 0.7 + shift * 1.7));
    context.beginPath();
    for (let x = -4; x <= U + 4; x += 3) context.lineTo(x, top(x));
    for (let x = U + 4; x >= -4; x -= 3) context.lineTo(x, bottom(x));
    context.closePath();
    context.globalAlpha = 0.86;
    context.fillStyle = rampAt(palette, band, bands);
    context.fill();
    context.globalAlpha = 1;
    context.strokeStyle = palette.line;
    context.lineWidth = 0.6;
    for (let line = 0; line <= 9; line += 1) {
      const mix = line / 9;
      context.beginPath();
      for (let x = -4; x <= U + 4; x += 3) {
        const y = top(x) * (1 - mix) + bottom(x) * mix;
        if (x === -4) context.moveTo(x, y);
        else context.lineTo(x, y);
      }
      context.stroke();
    }
  }
};

/** A geometric sleeve: a grid of shapes with a record sliding out over one corner. */
const record: Draw = (context, palette, random) => {
  const dark = random() < 0.5;
  context.fillStyle = dark ? palette.ramp[6] : palette.sky[0];
  context.fillRect(0, 0, U, U);
  const cell = U / 3;
  const colours = [palette.ramp[1], palette.ramp[3], palette.ramp[5], palette.sky[1], palette.sun[1]];
  for (let row = 0; row < 3; row += 1) {
    for (let column = 0; column < 3; column += 1) {
      const x = column * cell;
      const y = row * cell;
      const shape = Math.floor(random() * 6);
      const turn = Math.floor(random() * 4);
      context.save();
      context.translate(x + cell / 2, y + cell / 2);
      context.rotate((turn * Math.PI) / 2);
      context.translate(-cell / 2, -cell / 2);
      context.fillStyle = pick(colours, random);
      context.strokeStyle = pick(colours, random);
      context.beginPath();
      if (shape === 0) {
        context.moveTo(0, 0);
        context.arc(0, 0, cell, 0, Math.PI / 2);
        context.closePath();
        context.fill();
      } else if (shape === 1) {
        context.arc(cell / 2, cell, cell / 2, Math.PI, TAU);
        context.fill();
      } else if (shape === 2) {
        context.arc(cell / 2, cell / 2, cell * 0.36, 0, TAU);
        context.fill();
      } else if (shape === 3) {
        context.lineWidth = 5;
        for (let stripe = 8; stripe < cell; stripe += 13) {
          context.moveTo(stripe, 4);
          context.lineTo(stripe, cell - 4);
        }
        context.stroke();
      } else if (shape === 4) {
        context.moveTo(0, cell);
        context.lineTo(cell, cell);
        context.lineTo(0, 0);
        context.closePath();
        context.fill();
      }
      context.restore();
    }
  }
  // The record, half out of its sleeve.
  const corner = Math.floor(random() * 4);
  const radius = 74 + random() * 18;
  const x = corner % 2 === 0 ? 150 + random() * 30 : 60 - random() * 30;
  const y = corner < 2 ? 150 + random() * 30 : 60 - random() * 30;
  context.fillStyle = dark ? palette.ramp[5] : palette.ramp[6];
  context.beginPath();
  context.arc(x, y, radius, 0, TAU);
  context.fill();
  context.strokeStyle = palette.line;
  context.lineWidth = 0.55;
  for (let groove = radius - 4; groove > 26; groove -= 3.2) {
    context.beginPath();
    context.arc(x, y, groove, 0, TAU);
    context.stroke();
  }
  drawSun(context, palette, x, y, 22);
  context.fillStyle = dark ? palette.ramp[6] : palette.sky[0];
  context.beginPath();
  context.arc(x, y, 2.6, 0, TAU);
  context.fill();
};

/** Rings rising over a horizon, with their light on the water below. */
const orbits: Draw = (context, palette, random) => {
  fillSky(context, palette);
  const horizon = 138 + random() * 34;
  const x = 50 + random() * 140;
  const rings = 8 + Math.floor(random() * 4);
  const outer = 96 + random() * 40;
  context.save();
  context.beginPath();
  context.rect(0, 0, U, horizon);
  context.clip();
  for (let ring = 0; ring < rings; ring += 1) {
    const radius = outer * (1 - ring / rings);
    context.fillStyle = rampAt(palette, rings - 1 - ring, rings);
    context.beginPath();
    context.arc(x, horizon, radius, 0, TAU);
    context.fill();
    context.strokeStyle = palette.line;
    context.lineWidth = 0.6;
    for (let line = 1; line <= 3; line += 1) {
      context.beginPath();
      context.arc(x, horizon, radius - (line * outer) / rings / 4, 0, TAU);
      context.stroke();
    }
  }
  drawSun(context, palette, x, horizon, outer / rings);
  context.restore();
  // The water: the ring colours again, broken into short strokes.
  const water = context.createLinearGradient(0, horizon, 0, U);
  water.addColorStop(0, palette.ramp[4]);
  water.addColorStop(1, palette.ramp[6]);
  context.fillStyle = water;
  context.fillRect(0, horizon, U, U - horizon);
  for (let row = horizon + 3; row < U; row += 3.4) {
    const depth = (row - horizon) / (U - horizon);
    const span = outer * (1 - depth * 0.5);
    for (let stroke = 0; stroke < 5; stroke += 1) {
      const start = x - span + random() * span * 2;
      context.strokeStyle = rampAt(palette, Math.floor(random() * 4), 7);
      context.globalAlpha = 0.75 - depth * 0.5;
      context.lineWidth = 1.1;
      context.beginPath();
      context.moveTo(start, row);
      context.lineTo(start + 6 + random() * 22, row);
      context.stroke();
    }
  }
  context.globalAlpha = 1;
};

const TEMPLATES: Record<SleeveTemplate, Draw> = { contours, waves, record, orbits };

/** Paper grain, lighter and darker specks. */
function drawGrain(context: CanvasRenderingContext2D, random: Random, count: number) {
  for (let speck = 0; speck < count; speck += 1) {
    context.fillStyle = random() > 0.55 ? "rgba(255, 255, 255, 0.13)" : "rgba(21, 15, 39, 0.11)";
    context.fillRect(random() * U, random() * U, 0.7, 0.7);
  }
}

/** Draws a session's sleeve to fill the canvas. */
export function drawSleeve(canvas: HTMLCanvasElement, id: string) {
  const ratio = Math.min(MAX_RATIO, window.devicePixelRatio || 1);
  const width = Math.round(canvas.clientWidth * ratio);
  const height = Math.round(canvas.clientHeight * ratio);
  if (!width || !height) return;
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width;
    canvas.height = height;
  }
  const context = canvas.getContext("2d");
  if (!context) return;
  const design = sleeveDesign(id);
  const random = seeded(design.seed ^ 0x9e3779b9);
  context.save();
  context.setTransform(width / U, 0, 0, height / U, 0, 0);
  context.clearRect(0, 0, U, U);
  TEMPLATES[design.template](context, design.palette, random);
  // Small sleeves get less grain, so they stay clean.
  const scale = Math.min(1, (width * height) / (U * U * 2));
  drawGrain(context, random, Math.round(SLEEVE_GRAIN * scale));
  context.restore();
}
