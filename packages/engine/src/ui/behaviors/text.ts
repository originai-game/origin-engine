// Ported from ui-sdk (vercel-labs/ui, Apache-2.0, third_party/ui-sdk/LICENSE):
// packages/core/src/foundation/text/{typeahead,fuzzy,match}.ts.
// The typeahead's timeout counts the world's ticks (`useClock`), never the
// wall clock, so a replay matches the same item on the same tick.

/** `text` folded for matching: lower case, accents removed, the way the player's language folds them. */
export function normalize(text: string): string {
  return text.normalize("NFD").replace(/\p{M}/gu, "").toLocaleLowerCase();
}

/** Whether `index` in `text` starts a word (the text's start, or after a space or punctuation). */
function startsWord(text: string, index: number): boolean {
  if (index === 0) return true;
  return /[\s\p{P}]/u.test(text[index - 1]!);
}

const coverage = (needle: string, haystack: string) => (0.09 * needle.length) / haystack.length;

function wordStartIndex(haystack: string, needle: string, from: number): number {
  for (let index = from; index !== -1; index = haystack.indexOf(needle, index + 1)) {
    if (startsWord(haystack, index)) return index;
  }
  return -1;
}

// The query's letters in order, anywhere: each scores more at a word's start
// or right after the previous one, so "gp" finds "Great Potion".
function subsequenceScore(haystack: string, needle: string): number {
  let position = 0;
  let previous = -2;
  let bonus = 0;
  let letters = 0;
  for (const char of needle) {
    if (char === " ") continue;
    const found = haystack.indexOf(char, position);
    if (found === -1) return 0;
    letters++;
    if (startsWord(haystack, found)) bonus += 1;
    if (found === previous + 1) bonus += 1;
    previous = found;
    position = found + 1;
  }
  return letters ? 0.1 + (0.4 * bonus) / (2 * letters) : 0;
}

/**
 * How well `text` matches `query`, from 0 (no match) to 1 (the same text),
 * ignoring case and accents: the whole text, then a prefix, a word that
 * starts with the query, any substring, then its letters in order. What a
 * searchable item list or a command palette ranks by.
 */
export function fuzzyScore(text: string, query: string): number {
  const needle = normalize(query);
  if (!needle) return 1;
  const haystack = normalize(text);
  if (haystack === needle) return 1;
  const index = haystack.indexOf(needle);
  if (index === 0) return 0.9 + coverage(needle, haystack);
  if (index > 0) return (wordStartIndex(haystack, needle, index) !== -1 ? 0.75 : 0.6) + coverage(needle, haystack);
  return subsequenceScore(haystack, needle);
}

/** `fuzzyScore` over an item's label and its keywords (which count a little less, so a label match wins a tie). */
export function fuzzyFilter(item: { label: string; keywords?: readonly string[] | undefined }, query: string): number {
  let best = fuzzyScore(item.label, query);
  for (const keyword of item.keywords ?? []) best = Math.max(best, fuzzyScore(keyword, query) * 0.95);
  return best;
}

/**
 * `items` that match `query`, best first (a stable sort: equal scores keep
 * their order). `label` reads an item's text; `keywords` its other names.
 */
export function fuzzySort<T>(items: readonly T[], query: string, label: (item: T) => string, keywords?: (item: T) => readonly string[]): T[] {
  if (!normalize(query)) return [...items];
  return items
    .map((item, i) => ({ item, i, score: fuzzyFilter({ label: label(item), keywords: keywords?.(item) }, query) }))
    .filter((r) => r.score > 0)
    .sort((a, b) => b.score - a.score || a.i - b.i)
    .map((r) => r.item);
}

/** Whether a key event's name is one typeahead reads: one printable character (`KeyA` and `Digit1` as the engine names them, or the character). */
export function typeaheadChar(key: string): string | undefined {
  if (key.length === 1) return key;
  const m = /^(?:Key([A-Z])|Digit([0-9])|Numpad([0-9]))$/.exec(key);
  return m ? (m[1] ?? m[2] ?? m[3])!.toLowerCase() : key === "Space" ? " " : undefined;
}

/**
 * Typeahead as the WAI-ARIA practices describe it for menus, listboxes
 * and trees (ui-sdk's `createTypeahead`): typed characters build a query
 * that clears `timeout` seconds (0.5) after the last one, by the world's
 * clock, and the next item whose label starts with it matches. Pressing
 * the same character again steps through the items that start with it.
 *
 * `now` is the world's time in seconds (`() => useClock()().tick * useClock()().dt`
 * in a component). Answers `search(key, labels, current)`, the index to focus or
 * -1, with `reset()` and `active()` (a query is in progress, so Space
 * continues it rather than pressing).
 */
export function createTypeahead(now: () => number, timeout = 0.5) {
  let query = "";
  let lastKey = "";
  let stepping = false;
  let last = -Infinity;

  function reset() {
    query = "";
    lastKey = "";
    stepping = false;
  }

  function scan(labels: readonly string[], prefix: string, start: number) {
    const count = labels.length;
    for (let step = 0; step < count; step++) {
      const index = (((start + step) % count) + count) % count;
      if (normalize(labels[index]!).startsWith(prefix)) return index;
    }
    return -1;
  }

  function search(key: string, labels: readonly string[], current: number): number {
    const t = now();
    if (t - last > timeout) reset();
    const typed = typeaheadChar(key);
    // Space only continues a query; before one, it is the key that presses.
    if (typed === undefined || (typed === " " && !query)) return -1;
    last = t;
    const char = normalize(typed) || typed;
    stepping = char === lastKey && (stepping || query.length === 1);
    lastKey = char;
    query += char;
    const after = (q: string) => (current >= 0 && labels[current] && normalize(labels[current]!).startsWith(q) && q.length === 1 ? current + 1 : Math.max(current, 0));
    if (stepping) {
      const whole = scan(labels, query, Math.max(current, 0));
      return whole !== -1 ? whole : scan(labels, char, after(char));
    }
    return scan(labels, query, after(query));
  }

  return Object.assign(search, { reset, active: () => query.length > 0 && now() - last <= timeout });
}

/** What `createTypeahead` returns. */
export type Typeahead = ReturnType<typeof createTypeahead>;
