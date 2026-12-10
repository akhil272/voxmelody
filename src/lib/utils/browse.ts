/** A row of a browse list, such as a project or a music session. */
export interface BrowseItem {
  id: string;
  title: string;
  detail: string;
  updatedMs: number;
}

export type Age = "today" | "week" | "month" | "earlier";

const DAY = 86_400_000;

/** How long ago something changed, counted in calendar days. */
function ageOf(milliseconds: number, now: number): Age {
  const midnight = new Date(now).setHours(0, 0, 0, 0);
  if (milliseconds >= midnight) return "today";
  if (milliseconds >= midnight - 6 * DAY) return "week";
  return milliseconds >= midnight - 29 * DAY ? "month" : "earlier";
}

/** A newest-first list split by age, leaving out ages with nothing. */
export function groupByAge<T>(items: T[], changed: (item: T) => number, now = Date.now()): { age: Age; items: T[] }[] {
  const groups = new Map<Age, T[]>();
  for (const item of items) {
    const age = ageOf(changed(item), now);
    groups.set(age, [...(groups.get(age) ?? []), item]);
  }
  return [...groups].map(([age, list]) => ({ age, items: list }));
}

/** Every word searched for is somewhere in the text, whatever its capitals. */
export function matchesSearch(text: string, query: string) {
  const lower = text.toLowerCase();
  return query.toLowerCase().split(/\s+/).every((word) => lower.includes(word));
}
