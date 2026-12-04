/** Which tab the Studio's side panel shows, so a card can open Check from its flag. */
class InspectorStore {
  tab = $state("voice");
}

export const inspector = new InspectorStore();
