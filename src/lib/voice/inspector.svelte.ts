/** The review dialog open over the studio, so a card can open Check from its flag. */
class InspectorStore {
  review = $state<"words" | "check" | null>(null);
}

export const inspector = new InspectorStore();
