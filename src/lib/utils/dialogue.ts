import { DIALOGUE_SHARE, MAX_SPEAKER_NAME } from "#lib/constants.js";
import type { Dialogue } from "#lib/projects/types.js";

/** "John: Hello" or "[John] Hello"; a name is up to four words of letters, and never a number. */
const COLON_LABEL = new RegExp(`^\\s*([\\p{L}][\\p{L}'’.-]*(?: [\\p{L}][\\p{L}'’.-]*){0,3})\\s*:\\s+(\\S[\\s\\S]*)$`, "u");
const BRACKET_LABEL = /^\s*\[([^\]\n]{1,40})\]\s*(\S[\s\S]*)$/u;

/** A label at the start of a paragraph, and the text after it. */
function label(paragraph: string): { name: string; text: string } | null {
  const match = COLON_LABEL.exec(paragraph) ?? BRACKET_LABEL.exec(paragraph);
  if (!match) return null;
  const name = match[1].trim();
  if (name.length === 0 || name.length > MAX_SPEAKER_NAME) return null;
  return { name, text: match[2].trim() };
}

/** Paragraphs as the project splits them: separated by blank lines. */
function paragraphsOf(script: string): string[] {
  return script
    .split(/\n\s*\n/)
    .map((paragraph) => paragraph.trim())
    .filter((paragraph) => paragraph !== "");
}

/** The key that tells names apart, ignoring case. */
function nameKey(name: string) {
  return name.toLocaleLowerCase();
}

/**
 * The conversation in a script, when most paragraphs start with a name and at least two names
 * are each used more than once. "Note:" or "Step 1:" alone never make a conversation.
 */
export function detectDialogue(script: string): Dialogue | null {
  const paragraphs = paragraphsOf(script);
  if (paragraphs.length < 2) return null;
  const labels = paragraphs.map(label);
  const labelled = labels.filter((found) => found !== null);
  if (labelled.length < Math.max(2, Math.ceil(paragraphs.length * DIALOGUE_SHARE))) return null;
  const uses = new Map<string, { name: string; count: number }>();
  for (const { name } of labelled) {
    const key = nameKey(name);
    const known = uses.get(key);
    uses.set(key, { name: known?.name ?? name, count: (known?.count ?? 0) + 1 });
  }
  const repeated = [...uses.values()].filter(({ count }) => count > 1);
  if (repeated.length < 2) return null;
  const names = [...uses.values()].map(({ name }) => name);
  const keys = names.map(nameKey);
  // Unlabelled paragraphs stay with the speaker before them; any at the start go to the first.
  let current = 0;
  const lines: string[] = [];
  const order: number[] = [];
  paragraphs.forEach((paragraph, index) => {
    const found = labels[index];
    if (found) current = keys.indexOf(nameKey(found.name));
    lines.push(found ? found.text : paragraph);
    order.push(current);
  });
  return { names, script: lines.join("\n\n"), paragraphs: order };
}
