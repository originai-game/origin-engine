// The pages of `og preview ui --skin`: every painted part of a game's skin on
// a flat ground, drawn by the renderer the game draws with. A stretched frame
// is shown at the sizes that find its faults (as narrow as its ends, a
// label's width, long, and tall) and in each of its states; a picture drawn
// whole, with its openings outlined; a piece's picture as it is.
import type { SkinArt, Skin, SkinPart, SkinRect, SkinState } from "../ui/skin.ts";
import { pieceClass, pieceImage } from "../ui/skin.ts";
import { element, insert, prop, text, type UiNode } from "../ui/rt.ts";
import type { UiFrame } from "../ui/types.ts";


const MARGIN = 24;
/** The most a frame's part is drawn at, and what a picture drawn whole fits in. */
const ART = [500, 300] as const;
const ROW = { frame: 200, art: ART[1] + 50, pieces: 150 } as const;

type Sides = readonly [top: number, right: number, bottom: number, left: number];

function sides(v: UiFrame["slice"]): Sides {
  if (typeof v === "number") return [v, v, v, v];
  return v.length === 2 ? [v[0], v[1], v[0], v[1]] : v;
}

/** An element with its classes and style, holding `children`. */
function box(cls: string, style: Record<string, string>, ...children: UiNode[]): UiNode {
  const node = element("view");
  prop(node, "class", cls);
  prop(node, "style", style);
  for (const child of children) insert(node, child);
  return node;
}

function words(cls: string, value: string): UiNode {
  const node = element("text");
  prop(node, "class", cls);
  insert(node, text(value));
  return node;
}

const caption = (value: string) => words("font-mono text-xs text-white whitespace-nowrap", value);

function picture(src: string, width: number, height: number, cls = ""): UiNode {
  const node = element("image");
  prop(node, "class", cls);
  prop(node, "style", { width: `${width}px`, height: `${height}px` });
  prop(node, "src", src);
  return node;
}

/** Why a frame's corners are out of shape: they are drawn at one scale across and at another down. */
export function frameNote(name: string, frame: UiFrame): string | null {
  if ((frame.mode ?? "nine") !== "nine" || frame.width === undefined) return null;
  const from = sides(frame.slice), to = sides(frame.width);
  const scales = from.map((s, k) => (s > 0 ? to[k]! / s : null));
  const has = scales.filter((s): s is number => s !== null);
  const [least, most] = [Math.min(...has), Math.max(...has)];
  if (has.length === 0 || most <= least * 1.05) return null;
  return `${name}: its corners are out of shape: top, right, bottom and left are drawn at ${scales.map((s) => (s === null ? "-" : s.toFixed(2))).join(", ")} of the picture's size`;
}

/** The frame's part at the sizes that find its faults, or once in each of its states. */
function framed(name: string, part: SkinPart, states: boolean): UiNode {
  const border = sides(part.frame!.width ?? (part.frame!.mode === undefined || part.frame!.mode === "nine" ? part.frame!.slice : 0));
  const ends = Math.max(border[1] + border[3], 24);
  const label = Math.max(200, ends + 40);
  // A part that leaves its height to where it stands is drawn a button's.
  const own = /(^|\s)(min-)?(h|size)-/.test(part.class ?? "") ? "" : "56px";
  const one = (width: number, height = own, state?: SkinState) => {
    const node = element("view");
    prop(node, "part", name);
    prop(node, "class", "group/part relative flex-none grid place-items-center");
    prop(node, "style", { width: `${width}px`, minHeight: `${border[0] + border[2]}px`, height: height || undefined });
    if (state) {
      prop(node, `data-${state}`, true);
      const over = box("absolute inset-0", {});
      prop(over, "frame", part.states![state]);
      insert(node, over);
    }
    if (width > ends) insert(node, words(`relative ${pieceClass(part, "label")}`, state ?? "Label"));
    return node;
  };
  const drawn = states ? (Object.keys(part.states!) as SkinState[]).map((state) => one(label, own, state)) : [one(ends), one(label), one(Math.max(440, ends * 2)), one(label, "150px")];
  return box("flex flex-row items-start gap-x-6", {}, ...drawn);
}

function whole(art: SkinArt): UiNode {
  const [w, h] = art.size;
  const scale = Math.min(ART[0] / w, ART[1] / h);
  const node = box("relative flex-none", { width: `${w * scale}px`, height: `${h * scale}px` }, picture(art.src, w * scale, h * scale));
  const mark = (rects: Readonly<Record<string, SkinRect>> | undefined, line: string) => {
    for (const [name, [x0, y0, x1, y1, radius]] of Object.entries(rects ?? {})) {
      insert(node, box(`absolute border ${line}`, {
        left: `${x0 * scale}px`, top: `${y0 * scale}px`, width: `${(x1 - x0) * scale}px`, height: `${(y1 - y0) * scale}px`, borderRadius: `${(radius ?? 0) * scale}px`,
      }, words("font-mono text-[10px] leading-none text-white bg-black/70 self-start", name)));
    }
  };
  mark(art.open, "border-[#3cff78]");
  mark(art.face, "border-[#ff3cdc]");
  mark(art.short && { short: art.short }, "border-[#ffc83c]");
  return node;
}

/** The pages, each a component that fills a screen of `page` units, and what can be said without looking. */
export function skinPages(skin: Skin, page: { readonly width: number; readonly height: number }): { pages: (() => UiNode)[]; notes: string[] } {
  const items: { width: number; height: number; name: string; draw: () => UiNode }[] = [];
  const notes: string[] = [];
  const across = page.width - 2 * MARGIN;
  for (const [name, part] of Object.entries(skin.parts)) {
    if (part.frame) {
      items.push({ width: across, height: ROW.frame, name, draw: () => framed(name, part, false) });
      if (part.states) items.push({ width: across, height: ROW.frame, name: `${name}, in its states`, draw: () => framed(name, part, true) });
      for (const [as, frame] of [[name, part.frame], ...Object.entries(part.states ?? {}).map(([s, f]) => [`${name}, ${s}`, f] as const)] as const) {
        const note = frame && frameNote(as, frame);
        if (note) notes.push(note);
      }
    }
    if (part.art) items.push({ width: ART[0] + 20, height: ROW.art, name: `${name}: ${part.art.src}`, draw: () => whole(part.art!) });
    for (const piece of Object.keys(part.pieces ?? {})) {
      const src = pieceImage(part, piece);
      if (src) items.push({ width: 260, height: ROW.pieces, name: `${name}.${piece}`, draw: () => picture(src, 230, 110, "object-contain") });
    }
  }
  // Rows of one height, filled left to right; a page is as many as it holds.
  items.sort((a, b) => b.height - a.height);
  const pages: { x: number; y: number; item: (typeof items)[number] }[][] = [];
  let x = Infinity, y = Infinity, row = 0;
  for (const item of items) {
    if (x + item.width > page.width - MARGIN || item.height !== row) {
      y += row;
      x = MARGIN;
      row = item.height;
    }
    if (y + item.height > page.height - MARGIN) {
      pages.push([]);
      y = MARGIN;
    }
    pages.at(-1)!.push({ x, y, item });
    x += item.width;
  }
  return {
    notes,
    pages: pages.map((placed) => () =>
      box("absolute inset-0 bg-[#5c6272]", {}, ...placed.map(({ x, y, item }) =>
        box("absolute flex flex-col items-start gap-y-2", { left: `${x}px`, top: `${y}px`, width: `${item.width}px`, height: `${item.height}px` }, caption(item.name), item.draw())))),
  };
}
