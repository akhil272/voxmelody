import type { Rule } from "#lib/projects/types.js";

const WORD = /[\p{L}\p{N}]/u;
const SPECIAL = /[.*+?^${}()|[\]\\]/g;

function escape(text: string) {
  return text.replace(SPECIAL, "\\$&");
}

/** Matches either case of each letter, the way Rust compares words. */
function caseless(word: string) {
  return [...word]
    .map((character) => {
      const lower = character.toLowerCase();
      const upper = character.toUpperCase();
      return lower === upper || lower.length !== 1 || upper.length !== 1
        ? escape(character)
        : `[${escape(lower)}${escape(upper)}]`;
    })
    .join("");
}

/** A whole-word pattern for one rule: letters or digits may not touch either end. */
function rulePattern(rule: Rule) {
  const word = rule.word.trim();
  const before = WORD.test(word[0] ?? "") ? "(?<![\\p{L}\\p{N}])" : "";
  const after = WORD.test(word.at(-1) ?? "") ? "(?![\\p{L}\\p{N}])" : "";
  return `${before}${rule.matchCase ? escape(word) : caseless(word)}${after}`;
}

/** The same word, whatever its capitals unless both match case. */
export function sameWord(one: Rule, other: Rule) {
  return one.matchCase && other.matchCase ? one.word === other.word : one.word.toLowerCase() === other.word.toLowerCase();
}

/** One pattern finding every rule's word, longest first; null when there are none. */
export function wordPattern(rules: Rule[]): RegExp | null {
  const parts = rules
    .filter((rule) => rule.word.trim())
    .sort((one, other) => other.word.length - one.word.length)
    .map(rulePattern);
  return parts.length > 0 ? new RegExp(parts.join("|"), "gu") : null;
}

/** The rule behind a match. */
export function ruleFor(rules: Rule[], found: string) {
  return rules.find((rule) => new RegExp(`^${rulePattern(rule)}$`, "u").test(found));
}

/** Rules whose word appears in the text. */
export function wordsIn(text: string, rules: Rule[]) {
  return rules.filter((rule) => new RegExp(rulePattern(rule), "u").test(text));
}

/** The words that apply in a project: its own, then everyone's that it does not replace. */
export function effectiveWords(project: Rule[], all: Rule[]) {
  return [...project, ...all.filter((rule) => !project.some((own) => sameWord(own, rule)))];
}

/** A selection short enough to be a word or name to respell. */
export function isRespellable(text: string, limit: number) {
  const trimmed = text.trim();
  return trimmed.length > 0 && trimmed.length <= limit && !/[\n.!?。！？।]/u.test(trimmed);
}
