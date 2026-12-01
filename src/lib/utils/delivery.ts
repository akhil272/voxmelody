import { COPY, NATURAL_DELIVERY } from "#lib/constants.js";
import type { DeliveryOptions } from "#lib/models/types.js";
import type { Delivery, Sentence } from "#lib/projects/types.js";

/** A delivery's name, as the gutter and menus say it. */
export function deliveryLabel(delivery: Delivery): string {
  const { choices, instruction } = COPY.voice.delivery;
  return delivery.instruction ? instruction : (choices[delivery.choice] ?? delivery.choice);
}

/** Each sentence with its own delivery, as its label, for the gutter. */
export function sentenceDeliveries(sentences: Sentence[]): Record<number, string> {
  return Object.fromEntries(
    sentences.flatMap(({ id, own, delivery }) => (own.delivery && delivery ? [[id, deliveryLabel(own.delivery)]] : [])),
  );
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
