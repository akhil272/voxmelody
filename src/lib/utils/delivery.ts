import { COPY, NATURAL_DELIVERY } from "#lib/constants.js";
import type { DeliveryOptions } from "#lib/models/types.js";
import type { Delivery, Sentence } from "#lib/projects/types.js";

/** Neighbouring sentences said the same way. */
export interface DeliveryRun {
  ids: number[];
  delivery: Delivery;
  /** The first sentence's text, to tell runs in one passage apart. */
  text: string;
}

/** A delivery's name, as the passage and menus say it. */
export function deliveryLabel(delivery: Delivery): string {
  const { choices, custom } = COPY.voice.delivery;
  return delivery.instruction ? custom : (choices[delivery.choice] ?? delivery.choice);
}

/** A delivery's background: a light wash, or a stronger one while it is pointed at. */
export function deliveryTint(delivery: Delivery, strong = false): string {
  const name = delivery.instruction ? "custom" : delivery.choice;
  return `color-mix(in oklab, var(--delivery-${name}, var(--delivery-custom)) ${strong ? 24 : 12}%, transparent)`;
}

/** How a sentence is said now; null for the natural reading or a voice that cannot say its delivery. */
export function activeDelivery({ own, delivery }: Sentence): Delivery | null {
  return own.delivery && delivery?.choices.includes(own.delivery.choice) ? own.delivery : null;
}

/** A passage's deliveries, joining neighbouring sentences said the same way. */
export function deliveryRuns(sentences: Sentence[]): DeliveryRun[] {
  const runs: DeliveryRun[] = [];
  let previous: string | null = null;
  for (const sentence of sentences) {
    const delivery = activeDelivery(sentence);
    const key = delivery && JSON.stringify([delivery.choice, delivery.intensity, delivery.instruction]);
    if (delivery && key === previous) runs[runs.length - 1].ids.push(sentence.id);
    else if (delivery) runs.push({ ids: [sentence.id], delivery, text: sentence.text });
    previous = key;
  }
  return runs;
}

/**
 * What every one of these sentences' voices can do: the choices they share, and a strength or
 * an instruction only when all have it. Null when any voice has no delivery.
 */
export function sharedDelivery(sentences: Sentence[]): DeliveryOptions | null {
  if (sentences.length === 0 || sentences.some(({ delivery }) => !delivery)) return null;
  const all = sentences.map(({ delivery }) => delivery!);
  const choices = all[0].choices.filter((choice) => all.every((options) => options.choices.includes(choice)));
  if (!choices.includes(NATURAL_DELIVERY) || choices.length < 2) return null;
  return {
    choices,
    intensity: all.every((options) => options.intensity),
    instruction: all.every((options) => options.instruction),
  };
}

/** The delivery to save: none for the natural reading with nothing written. */
export function chosenDelivery(choice: string, intensity: number, instruction: string, options: DeliveryOptions): Delivery | null {
  const written = options.instruction ? instruction.trim() : "";
  if (choice === NATURAL_DELIVERY && !written) return null;
  return {
    choice,
    ...(options.intensity && choice !== NATURAL_DELIVERY ? { intensity } : {}),
    ...(written ? { instruction: written } : {}),
  };
}
