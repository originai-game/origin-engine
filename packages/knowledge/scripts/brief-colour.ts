import type { PaletteColour } from "./brief-types.ts";

/** sRGB bytes of `#rrggbb` (the `#` optional); null when it is not one. */
export function rgbOf(hex: string): [number, number, number] | null {
  const m = /^#?([0-9a-f]{6})$/i.exec(hex.trim());
  if (!m) return null;
  const n = parseInt(m[1]!, 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

const hex2 = (v: number) => Math.round(Math.min(1, Math.max(0, v)) * 255).toString(16).padStart(2, "0");
const toLinear = (c: number) => (c <= 0.04045 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4);
const toSrgb = (c: number) => (c <= 0.0031308 ? 12.92 * c : 1.055 * c ** (1 / 2.4) - 0.055);

/** OKLCH of an sRGB colour: lightness 0..1, chroma, hue in degrees. */
function oklch([r, g, b]: [number, number, number]): { l: number; c: number; h: number } {
  const [lr, lg, lb] = [r, g, b].map((v) => toLinear(v / 255)) as [number, number, number];
  const l = Math.cbrt(0.4122214708 * lr + 0.5363325363 * lg + 0.0514459929 * lb);
  const m = Math.cbrt(0.2119034982 * lr + 0.6806995451 * lg + 0.1073969566 * lb);
  const s = Math.cbrt(0.0883024619 * lr + 0.2817188376 * lg + 0.6299787005 * lb);
  const L = 0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s;
  const A = 1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s;
  const B = 0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s;
  return { l: L, c: Math.hypot(A, B), h: ((Math.atan2(B, A) * 180) / Math.PI + 360) % 360 };
}

/** Hue names by OKLCH hue angle: each band runs up to its bound. */
const HUES: readonly [number, string][] = [
  [15, "pink"],
  [45, "red"],
  [70, "orange"],
  [100, "amber"],
  [118, "yellow"],
  [135, "lime"],
  [165, "green"],
  [195, "teal"],
  [225, "cyan"],
  [250, "sky blue"],
  [275, "blue"],
  [295, "indigo"],
  [315, "violet"],
  [335, "purple"],
  [350, "magenta"],
  [360, "pink"],
];

/**
 * A name a person can say for an sRGB colour (`#e88058` "orange", `#100c18`
 * "near-black"): a lightness word and a hue from its OKLCH, greys by
 * lightness with a warm or cool cast, browns and creams by their hue.
 */
export function colourName(hex: string): string {
  const rgb = rgbOf(hex);
  if (!rgb) throw new Error(`'${hex}' is not an sRGB colour #rrggbb`);
  const { l, c, h } = oklch(rgb);
  if (l < 0.2 && c < 0.06) return "near-black";
  if (l > 0.97 && c < 0.02) return "white";
  if (c < 0.03) {
    const cast = c < 0.012 ? "" : h > 30 && h < 120 ? "warm " : h > 180 && h < 300 ? "cool " : "";
    const shade = l < 0.35 ? "dark " : l > 0.8 ? "light " : "";
    return `${shade}${cast}grey`;
  }
  const hue = HUES.find(([bound]) => h < bound)?.[1] ?? "pink";
  if ((hue === "orange" || hue === "amber" || hue === "red") && l < 0.55 && c < 0.16) return l < 0.35 ? "dark brown" : "brown";
  if ((hue === "amber" || hue === "yellow") && l > 0.9 && c < 0.1) return "cream";
  const shade = l < 0.35 ? "dark " : l < 0.48 ? "deep " : l > 0.82 && c < 0.12 ? "pale " : l > 0.72 ? "light " : "";
  const muted = c < 0.07 && shade !== "pale " ? "muted " : "";
  return `${shade}${muted}${hue}`;
}

/** A linear colour (three numbers, as a look may write one) as sRGB `#rrggbb`. */
export function linearHex(v: readonly number[]): string {
  return `#${v.slice(0, 3).map((x) => hex2(toSrgb(x))).join("")}`;
}

/**
 * The colours of a palette file, named: `.hex` (one `rrggbb` per line, `#`
 * optional, `;` comments) or GIMP `.gpl` (`r g b name` per colour; its names
 * are kept), as the cook reads them (og-cook `parse_palette`). Names are
 * made unique by a number (`dark purple 2`).
 */
export function parsePalette(file: string, text: string): PaletteColour[] {
  const gpl = file.toLowerCase().endsWith(".gpl");
  const out: { name: string; hex: string }[] = [];
  const lines = text.split(/\r?\n/);
  if (gpl && lines[0]?.trim() !== "GIMP Palette") throw new Error(`${file}: a .gpl palette starts with the line \`GIMP Palette\``);
  for (const [i, raw] of lines.entries()) {
    const line = raw.trim();
    if ((gpl && i === 0) || line === "" || line.startsWith(";") || (gpl && (line.startsWith("#") || /^(Name|Columns):/.test(line)))) continue;
    if (gpl) {
      const m = /^(\d+)\s+(\d+)\s+(\d+)\s*(.*)$/.exec(line);
      if (!m || [m[1], m[2], m[3]].some((v) => Number(v) > 255)) throw new Error(`${file}: line ${i + 1}: a colour is \`r g b [name]\` with 0-255 channels`);
      const hex = `#${[m[1], m[2], m[3]].map((v) => Number(v).toString(16).padStart(2, "0")).join("")}`;
      const own = m[4]!.trim();
      out.push({ name: own && !/^untitled$/i.test(own) ? own.toLowerCase() : colourName(hex), hex });
    } else {
      const h = line.replace(/^#/, "").split(/\s+/)[0]!;
      if (!rgbOf(h)) throw new Error(`${file}: line ${i + 1}: '${line}' is not an rrggbb colour`);
      const hex = `#${h.toLowerCase()}`;
      out.push({ name: colourName(hex), hex });
    }
  }
  if (out.length === 0) throw new Error(`${file}: the palette holds no colours`);
  const seen = new Map<string, number>();
  for (const c of out) seen.set(c.name, (seen.get(c.name) ?? 0) + 1);
  const count = new Map<string, number>();
  return out.map(({ name, hex }) => {
    if (seen.get(name)! < 2) return { name, hex };
    const n = (count.get(name) ?? 0) + 1;
    count.set(name, n);
    return { name: `${name} ${n}`, hex };
  });
}
