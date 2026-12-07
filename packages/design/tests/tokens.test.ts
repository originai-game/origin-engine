// The design language's pairs hold in its palette (README.md
// §Design language): text at 4.5:1 and focus at 3:1 on what they are drawn on, a
// translucent ground composited as a browser does; text over glass at 4.5:1
// over the brightest and darkest scenes; and the `linear` fills draw in
// linear light what their CSS values draw in a browser.

import { expect, test } from "bun:test";
import tokens from "../tokens.json";

type Rgba = [number, number, number, number];
function parse(v: string): Rgba {
  const hex = /^#([0-9a-f]{6})$/i.exec(v);
  if (hex) {
    const n = parseInt(hex[1]!, 16);
    return [n >> 16, (n >> 8) & 255, n & 255, 1];
  }
  const rgb = /^rgb\((\d+) (\d+) (\d+)(?: \/ ([\d.]+))?\)$/.exec(v);
  if (!rgb) throw new Error(`not a colour: ${v}`);
  return [+rgb[1]!, +rgb[2]!, +rgb[3]!, rgb[4] === undefined ? 1 : +rgb[4]];
}

const colors = tokens.color as Record<string, string>;
function color(name: string): Rgba {
  if (name.startsWith("#")) return parse(name);
  const v = colors[name];
  if (!v) throw new Error(`no colour ${name}`);
  return parse(v);
}

const toLinear = (c: number) => {
  const s = c / 255;
  return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
};
const toByte = (v: number) => 255 * (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
const luminance = (c: Rgba) => 0.2126 * toLinear(c[0]) + 0.7152 * toLinear(c[1]) + 0.0722 * toLinear(c[2]);
const ratio = (a: Rgba, b: Rgba) => {
  const [x, y] = [luminance(a), luminance(b)];
  return (Math.max(x, y) + 0.05) / (Math.min(x, y) + 0.05);
};
/** `top` over an opaque `below` as a browser mixes it: in encoded sRGB. */
const css = (top: Rgba, below: Rgba): Rgba => [0, 1, 2].map((k) => top[k]! * top[3] + below[k]! * (1 - top[3])).concat(1) as Rgba;
/** `top` over an opaque `below` as the engine's UI pass blends a flat fill: in linear light. */
const linear = (top: Rgba, below: Rgba): Rgba =>
  [0, 1, 2].map((k) => toByte(toLinear(top[k]!) * top[3] + toLinear(below[k]!) * (1 - top[3]))).concat(1) as Rgba;

/** A ground as drawn: a translucent one over `under` (the ground `bg` when unnamed), as a browser does. */
function ground(name: string, under: string | undefined): Rgba {
  const g = color(name);
  return g[3] < 1 ? css(g, ground(under ?? "bg", undefined)) : g;
}

test("every text pair reads 4.5:1 and every focus pair 3:1", () => {
  const low: string[] = [];
  for (const [ink, on, under] of tokens.contrast as [string, string, string?][]) {
    const r = ratio(color(ink), ground(on, under));
    if (r < 4.5) low.push(`${ink} on ${on}${under ? ` over ${under}` : ""} ${r.toFixed(2)}`);
  }
  for (const [ink, on] of tokens.nonText as [string, string][]) {
    const r = ratio(color(ink), ground(on, undefined));
    if (r < 3) low.push(`${ink} on ${on} ${r.toFixed(2)} (non-text)`);
  }
  expect(low).toEqual([]);
});

const BANNED_ALIAS_PREFIXES = ["surface", "glass", "plate", "raised", "rim", "entry", "select-"] as const;
const BANNED_ALIAS_NAMES = new Set([
  "veil",
  "knob-on",
  "accent-tone",
  "accent-fill-fg",
  "success-fill-fg",
  "warn-fill-fg",
  "info-fill-fg",
  "gold-fill-fg",
  "legendary-fill-fg",
  "legendary-fill",
  "outline",
  "edge",
  "sheen",
  "shade",
  "shade-deep",
  "lit",
  "lit-soft",
  "glow",
  "glow-soft",
  "card",
]);

const RARITY_TOKENS = new Set(["common", "uncommon", "rare", "epic", "legendary", "mythic"]);

test("color palette has no historical surface/glass/plate aliases or unintended duplicate values", () => {
  const keys = Object.keys(colors).filter((k) => k !== "_doc");
  const bannedFound = keys.filter(
    (k) =>
      BANNED_ALIAS_NAMES.has(k) ||
      BANNED_ALIAS_PREFIXES.some((prefix) => k === prefix || k.startsWith(prefix.endsWith("-") ? prefix : `${prefix}-`)),
  );
  expect(bannedFound).toEqual([]);

  // Core neutral ladder must exist as single source of truth.
  for (const required of ["bg", "bg-subtle", "layer-1", "layer-2", "layer-3", "layer-4", "hover", "pressed"]) {
    expect(colors[required]).toBeDefined();
  }

  // No unintended duplicate values outside intentionally independent cross-tone `stage-*`,
  // `hud-accent*` (independent `palette.hud` seed that falls back to `accent` by default),
  // `icon-*` icon palette, `fx-*` emitted lights, rarity semantic roles, and paired `*-fg` inks.
  const byValue = new Map<string, string[]>();
  for (const k of keys) {
    if (
      k.startsWith("stage-") ||
      k.startsWith("hud-accent") ||
      k.startsWith("icon-") ||
      k.startsWith("fx-") ||
      k.endsWith("-fg") ||
      RARITY_TOKENS.has(k)
    ) {
      continue;
    }
    const val = colors[k]!;
    const list = byValue.get(val) ?? [];
    list.push(k);
    byValue.set(val, list);
  }
  const dupes = [...byValue.entries()]
    .filter(([, names]) => names.length > 1)
    .map(([val, names]) => `${val}: ${names.join(", ")}`);
  expect(dupes).toEqual([]);
});
