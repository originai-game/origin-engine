// `og inspect ui` (docs/ui.md §6): what can be read off a laid-out UI,
// as facts with a path, never as verdicts. One checker, called by `og inspect ui`
// (ui-run.ts, over a screen set × breakpoints × locales) and by playtests (`checkUi`, from
// `@origingame/engine/ui-check`, on the frames a `dump_ui:<name>.uicheck.json`
// step saved). It reads one laid-out frame (`og_node_ui_frame`, the native
// host's reading of the TSX tree: elements, the accessibility tree,
// viewport, theme, drawn text lines, fills, overlaps and draw count)
// and, where there is one, the rendered frame (contrast on pixels).
//
// A finding is a fact about the frame that holds whatever the game's taste
// (an overlap, text cut by its clip, a control a pad cannot
// reach): the rule, the element path(s), what was measured, the prop that
// sets it and a way to change it. A measure is a number with no threshold
// (a text's contrast and size, a control's side, how far text grows with
// the player's text scale, the primary buttons of a layer, the element
// count): the engine holds none of them to a bar, and the knowledge
// skills say what a game usually wants. Both are JSON and text (`text`).
// The rules that need data later phases bring are listed in RULES with
// status "not checkable yet" and the reason, never skipped silently.

import { decodePng, type Image } from "./png.ts";
import { PICTURES, RULES, type Rect4, type UiCell, type UiDump, type UiElementDump, type UiFinding, type UiFrameSnapshot, type UiMeasure } from "./ui-check/schema.ts";
import { padFindings, padGraph } from "./ui-check/navigation.ts";
import { gated, laidRun, textBoxes } from "./ui-check/pixels.ts";
import { cellName } from "./ui-check/report.ts";

export { RULES } from "./ui-check/schema.ts";
export type { Rect4, RuleStatus, UiCell, UiDump, UiElementDump, UiFinding, UiFindingAt, UiFrameSnapshot, UiMeasure, UiRule } from "./ui-check/schema.ts";
export { neighbour, padFindings, padGraph } from "./ui-check/navigation.ts";
export { gated, luminance, median, pct, textBoxes, type TextBox } from "./ui-check/pixels.ts";
export { cellName, formatText, measureExtremes, mergeFindings } from "./ui-check/report.ts";
export { screensFromHelp, screensFromPlaytest } from "./ui-check/screens.ts";

const ruleOf = new Map(RULES.map((r) => [r.id, r]));

/** A role a player operates (focus, press, drag). */
const INTERACTIVE = new Set(["button", "link", "checkbox", "radio", "switch", "slider", "textbox", "combobox", "option", "tab", "spinbutton", "menuitem"]);
/**
 * Composite roles whose element takes the focus as one stop and moves its own cursor among what is inside; a
 * spinbutton's − and + are the pointer's shortcuts for the Left and Right it takes as one stop (the ARIA pattern).
 */
const COMPOSITES = new Set(["listbox", "grid", "tree", "radiogroup", "spinbutton"]);
/** og-ui's widgets that draw their own hover and press (and sound them through the style). */
const FEEDBACK_KINDS = new Set(["button", "action", "chip", "stepper", "toggle", "checkbox", "radio", "slider", "field", "textarea", "select", "option", "tab", "link", "joystick", "dpad"]);
/** Touch controls: the player's thumbs on a HUD, not part of pad navigation. */
const TOUCH_CONTROLS = new Set(["joystick", "dpad", "action"]);
/** Containers: they place, they show nothing of their own. */
const CONTAINERS = new Set(["anchor", "row", "column", "panel", "scroll", "spacer", "group", "stack", "grid", "root", ""]);

const r1 = (x: number) => Math.round(x * 10) / 10;
const area = (r: Rect4) => Math.max(0, r[2]) * Math.max(0, r[3]);
const rectOf = (e: { x: number; y: number; width: number; height: number }): Rect4 => [e.x, e.y, e.width, e.height];
function intersect(a: Rect4, b: Rect4): Rect4 {
  const x = Math.max(a[0], b[0]), y = Math.max(a[1], b[1]);
  return [x, y, Math.min(a[0] + a[2], b[0] + b[2]) - x, Math.min(a[1] + a[3], b[1] + b[3]) - y];
}
const sameRect = (a: Rect4, b: Rect4) => a.every((v, i) => Math.abs(v - b[i]!) < 0.6);
/** `path` is `anc` or inside it. */
const within = (path: string, anc: string) => path === anc || path.startsWith(anc + "/");

/**
 * Each element's probe path. Older dumps reconstruct it from the
 * accessibility tree, or its parent's path and id.
 */
export function elementPaths(f: Pick<UiFrameSnapshot, "elements" | "a11y">): string[] {
  const out: string[] = [];
  for (const [i, e] of f.elements.entries()) {
    if (e.path !== undefined) {
      out.push(e.path);
      continue;
    }
    const node = e.role ? f.a11y.nodes.find((n) => n.role === e.role && sameRect(n.rect, rectOf(e)) && n.path.endsWith(e.id)) : undefined;
    if (node) {
      out.push(node.path);
      continue;
    }
    let parent = "";
    if (e.parent) for (let j = i - 1; j >= 0; j--) if (f.elements[j]!.id === e.parent) {
      parent = out[j]!;
      break;
    }
    out.push(parent ? `${parent}/${e.id}` : e.id);
  }
  return out;
}

/** The text without a trailing ellipsis, for matching a cut line to its element. */
const stem = (t: string) => t.trim().replace(/(…|\.\.\.)$/, "");

/**
 * The element that emitted the line. Only older frames guess among elements whose
 * box touches the line's box, the one showing the same text (or the text
 * the line is a piece of: a wrapped line, an ellipsis), else the smallest.
 * An element's box is its visible part (a scroll container cuts it), so a
 * point of the line (its centre) may lie outside it while the line is its.
 */
function owner(f: UiFrameSnapshot, line: UiFrameSnapshot["texts"][number], paths: string[]): number {
  if (line.source !== undefined) return line.source.path === null ? -1 : paths.indexOf(line.source.path);
  const [x, y, w, h] = line.bounds;
  const want = stem(line.text).toLocaleUpperCase();
  let best = -1, bestScore = Infinity;
  for (const [i, e] of f.elements.entries()) {
    if (e.x > x + w + 0.5 || e.y > y + h + 0.5 || e.x + e.width < x - 0.5 || e.y + e.height < y - 0.5) continue;
    // The element keeps its source text: a step's uppercase draws "EASY" for "Easy".
    const text = (e.text ?? "").toLocaleUpperCase();
    const same = !!e.text && (text === line.text.toLocaleUpperCase() || (want !== "" && text.includes(want)));
    // How much of the line the box covers: a shaped line (Arabic, drawn as glyph ids) matches no element's text, and
    // the smallest box it touched was a neighbour's (a card's turn under its title, a player's number by his label).
    const cover = (Math.max(0, Math.min(x + w, e.x + e.width) - Math.max(x, e.x)) * Math.max(0, Math.min(y + h, e.y + e.height) - Math.max(y, e.y))) / Math.max(1e-6, w * h);
    // A matching text first, then any text, by how much of the line each covers, then the smallest box: a line drawn
    // inside a picture (a minimap's north letter) still has the element a scroll edge cuts.
    const score = (same ? 0 : e.text ? 1e12 : 2e12) + (1 - Math.min(1, cover)) * 1e9 + e.width * e.height;
    if (score < bestScore) {
      best = i;
      bestScore = score;
    }
  }
  return best;
}

/** Linear to sRGB, 0 to 1. */
const srgb = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
/** The same opaque colour (sRGB within about 2/255 a channel; a translucent fill is never the primary). */
const near = (a: number[], b: number[]) => (a[3] ?? 1) >= 0.95 && [0, 1, 2].reduce((n, k) => n + Math.abs(srgb(a[k]!) - srgb(b[k]!)), 0) < 0.025;

export interface CheckOptions {
  /** Rules to leave out. */
  skip?: readonly string[];
}

export interface MeasureOptions {
  /** The rendered frame (device pixels), for contrast; without one contrast is not measured for this frame. */
  image?: Image | null;
}

/**
 * The frame's lines of text as drawn once: one line drawn as several pieces
 * of one string at one place, each clipped to a part of it (a meter's label
 * in the fill's ink over the fill and the track's ink past it), is one line
 * whose clip is the pieces' together. Each piece alone looks cut, and a
 * piece more at one scale than another would shift the scale rule's match.
 */
function drawnTexts(f: UiFrameSnapshot): UiFrameSnapshot["texts"] {
  const by = new Map<string, UiFrameSnapshot["texts"][number]>();
  for (const t of f.texts) {
    // An ancestor cut the entire element out of view, not its text out of
    // its own box. Keep it in the raw dump, but do not measure invisible ink.
    const shown = intersect(t.bounds, t.clip);
    if (t.source?.clipped && (shown[2] <= 0 || shown[3] <= 0)) continue;
    const k = `${t.source?.path ?? ""}\u0000${t.text}\u0000${t.size}\u0000${t.bounds.join(",")}`;
    const had = by.get(k);
    if (!had) {
      by.set(k, { ...t, clip: [...t.clip] as Rect4 });
      continue;
    }
    const [x0, y0] = [Math.min(had.clip[0], t.clip[0]), Math.min(had.clip[1], t.clip[1])];
    const x1 = Math.max(had.clip[0] + had.clip[2], t.clip[0] + t.clip[2]);
    const y1 = Math.max(had.clip[1] + had.clip[3], t.clip[1] + t.clip[3]);
    had.clip = [x0, y0, x1 - x0, y1 - y0];
  }
  return [...by.values()];
}

/** Every finding one frame shows, for the cell it was taken in (its numbers are `measureFrame`'s). */
export function checkFrame(frame: UiFrameSnapshot, cell: UiCell, opts: CheckOptions = {}): UiFinding[] {
  const f: UiFrameSnapshot = { ...frame, texts: drawnTexts(frame) };
  const out: UiFinding[] = [];
  const skip = new Set(opts.skip ?? []);
  const where = cellName(cell);
  const v = f.viewport;
  const paths = elementPaths(f);
  const byPath = new Map(paths.map((p, i) => [p, i]));
  const add = (rule: string, x: Omit<UiFinding, "rule" | "cells" | "at"> & { rect?: Rect4 | null }) => {
    if (skip.has(rule)) return;
    const e = f.elements[byPath.get(x.paths[0] ?? "") ?? -1];
    const rect = x.rect !== undefined ? x.rect : e ? rectOf(e) : null;
    const measure = { ...(x.value === undefined ? {} : { value: x.value }), ...(x.unit === undefined ? {} : { unit: x.unit }) };
    out.push({ rule, paths: x.paths, measured: x.measured, prop: x.prop, fix: x.fix, cells: [where], ...measure, at: [{ cell: where, viewport: [v.width, v.height], rect: rect && (rect.map(r1) as Rect4), ...(x.value === undefined ? {} : { value: x.value }) }] });
  };
  const kindAt = (p: string) => f.elements[byPath.get(p) ?? -1]?.kind ?? "";
  const underTouch = (i: number) => {
    for (const [j, e] of f.elements.entries()) if (TOUCH_CONTROLS.has(e.kind ?? "") && within(paths[i]!, paths[j]!)) return true;
    return false;
  };
  const pseudo = cell.locale === "pseudo" ? " under the pseudo-locale" : "";

  // Overlap: the outermost pairs (a pair whose elements are both inside an
  // already listed pair's says nothing new).
  const pairs = [...f.overlaps].sort((a, b) => a.path.split("/").length + a.other.split("/").length - (b.path.split("/").length + b.other.split("/").length));
  const listed: Array<{ path: string; other: string }> = [];
  for (const o of pairs) {
    if (listed.some((l) => (within(o.path, l.path) && within(o.other, l.other)) || (within(o.path, l.other) && within(o.other, l.path)))) continue;
    listed.push(o);
    add("overlap", {
      paths: [o.path, o.other],
      rect: o.rect,
      value: r1(o.rect[2] * o.rect[3]),
      unit: "CSS px²",
      measured: `${r1(o.rect[2])}×${r1(o.rect[3])} CSS px overlap at ${r1(o.rect[0])},${r1(o.rect[1])}${o.inFlow ? " (content in sibling flow areas)" : ""}${pseudo}`,
      prop: o.inFlow ? `${o.path}: size, gap, wrap or overflow of its layout` : `${o.path}: anchor, offset or insets`,
      fix: o.inFlow
        ? `review the intersection at ${v.breakpoint}: give content room, clip deliberately, or declare intentional overlap with data-og-overlap`
        : `move ${o.path} off ${o.other} at ${v.breakpoint} (a breakpoint variant of its anchor or offset, or one group for both); an overlap the design means stays`,
    });
  }

  // Text: cut by its clip, drawn past its box, truncated.
  const sideways = f.sideways ?? [];
  const inSideways = (path: string) => sideways.some((d) => path.startsWith(`${d}/`));
  for (const t of f.texts) {
    if (!/[\p{L}\p{N}]/u.test(t.text)) continue;
    const [, , w, h] = t.bounds;
    const i = owner(f, t, paths);
    const path = t.source?.path ?? (i >= 0 ? paths[i]! : `text "${t.text.slice(0, 24)}"`);
    const e = i >= 0 ? f.elements[i]! : undefined;
    const policy = e?.textOverflow;
    const shown = intersect(t.bounds, t.clip);
    const cutX = w - Math.max(0, shown[2]);
    const cutY = h - Math.max(0, shown[3]);
    // An inline overflow choice does not excuse a box cutting its height.
    const ellipsis = /(…|\.\.\.)$/.test(t.text.trim());
    const intentional = cutY <= h * 0.3 && (
      ((policy === "clip" || policy === "ellipsis") && (cutX > 1 || ellipsis)) ||
      (policy === "-og-scroll" && (e?.textScrollActive || f.viewport.reducedMotion))
    );
    // A scroll container's edge (the probe marks the element clipped) cuts a
    // row at its top or bottom: the rest scrolls into view. A cut across the
    // line scrolls into view too inside a sideways scroller (a row of tabs or
    // chips); elsewhere (a right-to-left line past its box's start, the kit's
    // gallery in Arabic) it stays.
    if ((t.source?.clipped ?? e?.clipped) && (cutX <= 1 || inSideways(path))) continue;
    // What the cut took, along the axis it cut: never "0 px" for a line cut top or bottom.
    const cut = [cutX > 1 ? `${r1(cutX)} CSS px of its width` : "", cutY > h * 0.3 ? `${r1(cutY)} of its ${r1(h)} CSS px height` : ""].filter(Boolean).join(" and ");
    if (!intentional && (cutX > 1 || cutY > h * 0.3)) {
      add("text-cut", {
        paths: [path],
        rect: t.bounds,
        measured: `"${t.text.slice(0, 32)}" cut by its clip: ${cut}${pseudo}`,
        prop: `${path}: text-overflow: ellipsis and line-clamp, or its box's width`,
        fix: "let the box grow with its text, wrap it, or cut it with an ellipsis and give it a tooltip",
      });
    } else if (!intentional && e && !PICTURES.has(e.kind ?? "") && w > e.width + 1.5 && (e.kind === "label" || e.kind === "button")) {
      add("text-cut", {
        paths: [path],
        rect: t.bounds,
        value: r1(w - e.width),
        unit: "CSS px",
        measured: `"${t.text.slice(0, 32)}" is ${r1(w)} CSS px in a ${r1(e.width)} px box${pseudo}`,
        prop: `${path}: width (fit or grow), or ellipsis`,
        fix: "no box is sized to its English text (§15.3): let it fit its text, or wrap",
      });
    }
    if (!intentional && ellipsis && e && !/(…|\.\.\.)$/.test(e.text.trim())) {
      add("text-truncated", {
        paths: [path],
        measured: `"${e.text.slice(0, 40)}" drawn as "${t.text.slice(0, 40)}"${pseudo}`,
        prop: `${path}: a title= tooltip on it, or its width`,
        fix: "give it a tooltip (title= on the element) or room for the whole text; a tooltip cannot be seen in the frame data yet, so check that one exists",
      });
    }
  }

  // Laid out past the screen with nothing to scroll to it (og-ui's own warning).
  for (const w of f.warnings) {
    const m = /^'([^']+)' is laid out (\d+) px past the (\d+x\d+) screen/.exec(w);
    if (m) add("offscreen", {
      paths: [m[1]!],
      value: Number(m[2]),
      unit: "CSS px",
      measured: `${m[2]} CSS px past the ${m[3]} screen${pseudo}`,
      prop: `${m[1]}: its container (a scroll container), step or direction`,
      fix: "fit the screen (a smaller step, fewer rows, a row instead of a column) or put it in a scroll container",
    });
  }

  // Safe area and the shell's covered region: what shows something.
  const [sl, st, sr, sb] = v.safeArea;
  const safe: Rect4 = [sl, st, v.width - sl - sr, v.height - st - sb];
  const surface = v.width * v.height;
  const placed = new Set<string>();
  for (const [i, e] of f.elements.entries()) {
    const shows = !CONTAINERS.has(e.kind ?? "") || INTERACTIVE.has(e.role ?? "") || /[\p{L}\p{N}]/u.test(e.text);
    if (!shows || e.width * e.height <= 0 || e.width * e.height >= 0.9 * surface || e.clipped) continue;
    const r = rectOf(e);
    // One finding per placed group: the outermost element out of bounds.
    if ([...placed].some((p) => within(paths[i]!, p))) continue;
    const inside = intersect(r, safe);
    const outside = area(r) - Math.max(0, inside[2]) * Math.max(0, inside[3]);
    if (outside > 1) {
      placed.add(paths[i]!);
      add("safe-area", {
        paths: [paths[i]!],
        value: r1(outside),
        unit: "CSS px²",
        measured: `${r1(outside)} CSS px² outside the safe area (${safe.map(r1).join(", ")})`,
        prop: `${paths[i]!}: its insets`,
        fix: "inset it with `p-hud` / `top-hud-*` (a HUD or screen inside the safe + ultrawide band) or `p-safe` / `top-safe-*` (raw device safe area), or wrap the screen in `<ScreenStage>` / `<HudStage>`",
      });
    }
    const c = v.covered;
    if (c[2] > 0 && c[3] > 0) {
      const under = intersect(r, c);
      if (under[2] > 0.5 && under[3] > 0.5) add("covered", {
        paths: [paths[i]!],
        rect: under,
        measured: `${r1(under[2])}×${r1(under[3])} CSS px under the shell's control at ${c.map(r1).join(", ")}`,
        prop: `${paths[i]!}: its placement`,
        fix: "inset it with `p-hud` / `p-safe` (or `<ScreenStage>` / `<HudStage>`): both clear the player shell's Back (`Viewport.covered`)",
      });
    }
  }

  // Focus: from the default focus, by pad, every control keys reach; and back.
  // A screen that took the pad itself (og.ui.setNavigation(false): a HUD whose pad drives the game) has no
  // focus to walk: its controls answer the actions bound to the pad, so neither reach rule applies.
  const walked = f.a11y.navigation !== false;
  const order = f.a11y.focusOrder;
  const nodes = !walked ? [] : order.map((p) => f.a11y.nodes.find((n) => n.path === p)).filter((n): n is NonNullable<typeof n> => !!n && !n.states.includes("offscreen"));
  if (nodes.length > 0) {
    const start = Math.max(0, nodes.findIndex((n) => n.path === f.a11y.focused));
    // Each control's part in view (its element's box, which a scroll cuts) and the scroll it sits in.
    const scrolls = f.elements.map((e, k) => (e.kind === "scroll" ? paths[k]! : null)).filter((p): p is string => !!p);
    const views = nodes.map((n) => {
      const k = byPath.get(n.path);
      const e = k === undefined ? undefined : f.elements[k];
      const scroller = scrolls.filter((sp) => within(n.path, sp) && sp !== n.path).sort((a, b) => b.length - a.length)[0] ?? "";
      return { shown: e ? ([e.x, e.y, e.width, e.height] as Rect4) : null, scroller };
    });
    for (const p of padFindings(padGraph(nodes.map((n) => n.rect), views), start)) {
      const n = nodes[p.index]!, from = nodes[start]!.path;
      if (p.rule === "focus-reach") add("focus-reach", {
        paths: [n.path, from],
        measured: `no pad direction leads from ${from} to it`,
        prop: `${n.path}: its place in the layout (pads go to the nearest control in a direction; two controls in one place hide the second)`,
        fix: "line it up with its neighbours (a row or column the d-pad walks), or move the default focus (autofocus)",
      });
      else add("focus-trap", {
        paths: [n.path],
        measured: `from ${n.path} no pad path leads back to ${from}`,
        prop: `${n.path}: its place in the layout`,
        fix: "every control reaches every other by d-pad: line the controls up in rows and columns",
      });
    }
  }
  const reach = new Set(order);
  // A dialog takes the pad and the pointer: what is behind it is meant to be out of reach.
  const topModal = f.elements.map((e, i) => (e.kind === "modal" ? paths[i]! : null)).filter((p): p is string => !!p).at(-1);
  // A composite widget the pad focuses as one stop walks its own options with a cursor (a card hand's listbox, an
  // inventory's grid): its options are reached through it.
  const composites = f.a11y.nodes.filter((n) => COMPOSITES.has(n.role) && reach.has(n.path)).map((n) => n.path);
  for (const n of f.a11y.nodes) {
    if (!walked || !INTERACTIVE.has(n.role) || n.states.includes("disabled") || n.states.includes("offscreen") || reach.has(n.path)) continue;
    if (topModal && !within(n.path, topModal)) continue;
    if (composites.some((c) => c !== n.path && within(n.path, c))) continue;
    const i = byPath.get(n.path);
    if (i !== undefined && underTouch(i)) continue;
    if (TOUCH_CONTROLS.has(kindAt(n.path))) continue;
    add("focus-reach", {
      paths: [n.path],
      measured: "not focusable: keys and pads cannot reach it",
      prop: `${n.path}: focusable (an interactive container takes \`nav\`), or og.ui.setNavigation on this screen`,
      fix: "make it focusable, or give the action a button or glyph a pad has",
    });
  }

  // Feedback: sounds in a styled game; states on custom interactive containers.
  // A focus move sounds `focus`, else `hover`: one of them is enough for it.
  const heard = (ev: string) => f.sounds[ev] === true || (ev === "focus" && f.sounds.hover === true);
  if (f.style !== "") for (const ev of ["hover", "focus", "press"]) if (!heard(ev)) add("feedback", {
    paths: ["(style)"],
    measured: ev === "focus"
      ? `the style ${f.style} has no focus sound: the keys and a pad move through its menus in silence`
      : `the style ${f.style} has no ${ev} sound`,
    prop: `the style's \`sounds ${ev}\` (or og.ui.configure({ sounds: { ${ev} } }))`,
    fix: "give the style its hover, focus and press sounds",
  });
  const stated = new Set(f.motion.filter((m) => m.states.length > 0).map((m) => m.path));
  for (const [i, e] of f.elements.entries()) {
    if (!INTERACTIVE.has(e.role ?? "") || FEEDBACK_KINDS.has(e.kind ?? "") || e.disabled) continue;
    if ([...stated].some((p) => within(paths[i]!, p))) continue;
    add("feedback", {
      paths: [paths[i]!],
      measured: `a custom ${e.role} (${e.kind || "container"}) with no visual states`,
      prop: `${paths[i]!}: :hover and :active rules in its CSS`,
      fix: "give it hover and press states (§7.3), or make it a document <button>",
    });
  }

  return out;
}


/**
 * Every number one frame shows, for the cell it was taken in, held to no
 * bar: each live text's contrast on the drawn pixels (with `image`), each
 * text's size, each control's shorter side on a coarse pointer, the primary
 * buttons per layer and the element count. The `screens` guide says what a
 * game usually wants of them.
 */
export function measureFrame(frame: UiFrameSnapshot, cell: UiCell, opts: MeasureOptions = {}): UiMeasure[] {
  const f: UiFrameSnapshot = { ...frame, texts: drawnTexts(frame) };
  const out: UiMeasure[] = [];
  const where = cellName(cell);
  const v = f.viewport;
  const paths = elementPaths(f);
  const byPath = new Map(paths.map((p, i) => [p, i]));
  const add = (measure: string, x: Omit<UiMeasure, "measure" | "cell" | "rect"> & { rect?: Rect4 | null }) => {
    const e = f.elements[byPath.get(x.paths[0] ?? "") ?? -1];
    const rect = x.rect !== undefined ? x.rect : e ? rectOf(e) : null;
    out.push({ measure, paths: x.paths, value: x.value, unit: x.unit, detail: x.detail, prop: x.prop, cell: where, rect: rect && (rect.map(r1) as Rect4) });
  };
  const kindAt = (p: string) => f.elements[byPath.get(p) ?? -1]?.kind ?? "";
  const underTouch = (i: number) => {
    for (const [j, e] of f.elements.entries()) if (TOUCH_CONTROLS.has(e.kind ?? "") && within(paths[i]!, paths[j]!)) return true;
    return false;
  };

  // Text sizes.
  const dense = f.dense ?? [];
  const isDense = (path: string) => dense.some((d) => path === d || path.startsWith(`${d}/`));
  for (const t of f.texts) {
    if (!/[\p{L}\p{N}]/u.test(t.text)) continue;
    const i = owner(f, t, paths);
    const path = t.source?.path ?? (i >= 0 ? paths[i]! : `text "${t.text.slice(0, 24)}"`);
    add("text-size", {
      paths: [path],
      rect: t.bounds,
      value: r1(t.size),
      unit: "CSS px",
      detail: `"${t.text.slice(0, 32)}"${i >= 0 && isDense(path) ? " (dense)" : ""} at ${v.width}×${v.height}${v.coarsePointer ? " on touch" : ""}`,
      prop: `${path}: step (the type ramp's step)`,
    });
  }

  // Touch targets: each control's shorter side on a coarse pointer.
  if (v.coarsePointer) for (const [i, e] of f.elements.entries()) {
    if (!INTERACTIVE.has(e.role ?? "") || e.disabled || e.clipped) continue;
    const inline = e.kind === "link" && kindAt(paths[i]!.slice(0, paths[i]!.lastIndexOf("/"))) === "richtext";
    add("touch-target", {
      paths: [paths[i]!],
      value: r1(Math.min(e.width, e.height)),
      unit: "CSS px",
      detail: `${r1(e.width)}×${r1(e.height)} CSS px${inline ? ", a link inline in a sentence" : ""}`,
      prop: `${paths[i]!}: size or hitSlop`,
    });
  }

  // Contrast, on the drawn pixels: live text only (dimmed, disabled, decorative and over-the-scene text has no UI
  // ground to read against; textBoxes and gated leave it out).
  if (opts.image) {
    const scale = opts.image.width / v.width;
    const scaled: UiDump = { tick: 0, elements: f.elements.map((e) => ({ ...e, x: e.x * scale, y: e.y * scale, width: e.width * scale, height: e.height * scale })) };
    const high = cell.highContrast || v.highContrast || f.contrast === "high";
    const laid = (n: number) => {
      const r = laidRun(f, f.elements[n]!);
      return r && r !== "hidden" ? { ink: r.ink, box: r.box.map((v) => v * scale) as Rect4 } : r;
    };
    for (const b of textBoxes(opts.image, scaled, laid)) {
      if (!gated(f, f.elements[b.index]!)) continue;
      add("contrast", {
        paths: [paths[b.index]!],
        value: b.contrast,
        unit: ":1",
        detail: `"${b.text.slice(0, 32)}"${high ? " in high contrast" : ""}`,
        prop: "the style's ink and ground tokens (palette)",
      });
    }
  }

  // Primary actions: buttons filled with the primary colour, per layer (the base and each modal).
  const modals = f.elements.map((e, i) => (e.kind === "modal" ? paths[i]! : null)).filter((p): p is string => !!p);
  const layerOf = (p: string) => modals.filter((m) => within(p, m)).at(-1) ?? "base";
  const primaries = new Map<string, string[]>();
  for (const [i, e] of f.elements.entries()) {
    if (e.role !== "button" || e.disabled || underTouch(i) || TOUCH_CONTROLS.has(e.kind ?? "")) continue;
    const filled = f.fills.some((fl) => sameRect(fl.rect, rectOf(e)) && f.primary.some((p) => near(fl.color, p)));
    if (!filled) continue;
    const l = layerOf(paths[i]!);
    primaries.set(l, [...(primaries.get(l) ?? []), paths[i]!]);
  }
  for (const [layer, ps] of primaries) add("primary-actions", {
    paths: ps,
    rect: null,
    value: ps.length,
    unit: "buttons",
    detail: `in ${layer === "base" ? "the screen" : layer}`,
    prop: "each button's variant (`primary`, `secondary`, `quiet`)",
  });

  // The element count.
  add("elements", { paths: ["(frame)"], rect: null, value: f.stats.elements, unit: "elements", detail: `${f.draws} draw commands`, prop: "the screen's structure (a document's <list> virtualises long lists)" });
  return out;
}

/**
 * The text-scale measure: each text the 100 % frame draws, found again in
 * the scaled frame (by the element that draws it and its words, in drawing
 * order), as the percentage of its 100 % size it is drawn at. A text that
 * follows UiDesc.textScale reads the cell's scale (200 at 200 %); a fixed
 * pixel size, or a text drawn by the game from the style's authored
 * tokens, reads less.
 */
export function measureScale(baseFrame: UiFrameSnapshot, scaledFrame: UiFrameSnapshot, cell: UiCell): UiMeasure[] {
  if (cell.scale === 100) return [];
  const base = { ...baseFrame, texts: drawnTexts(baseFrame) };
  const scaled = { ...scaledFrame, texts: drawnTexts(scaledFrame) };
  const out: UiMeasure[] = [];
  // Each line by the element that draws it and its words: paired by words alone in draw order, a "2" on a card's badge
  // was measured against a "2" in a list row once the larger text showed fewer cards. An element the scaled frame no
  // longer shows (scrolled or windowed out) has nothing to compare.
  const basePaths = elementPaths(base), scaledPaths = elementPaths(scaled);
  const keyOf = (f: typeof base, paths: string[], t: (typeof base.texts)[number]) => {
    const i = owner(f, t, paths);
    const path = t.source?.path ?? (i >= 0 ? paths[i]! : "");
    return { key: `${path}\u0000${t.text}`, path };
  };
  const left = new Map<string, number[]>();
  for (const t of scaled.texts) {
    const { key } = keyOf(scaled, scaledPaths, t);
    left.set(key, [...(left.get(key) ?? []), t.size]);
  }
  const seen = new Set<string>();
  for (const t of base.texts) {
    if (!/[\p{L}\p{N}]/u.test(t.text) || t.size <= 0) continue;
    const { key, path: owned } = keyOf(base, basePaths, t);
    const size = left.get(key)?.shift();
    if (size === undefined || seen.has(key)) continue;
    seen.add(key);
    const path = owned || `text "${t.text.slice(0, 24)}"`;
    out.push({
      measure: "text-scale",
      paths: [path],
      value: Math.round((100 * size) / t.size),
      unit: "%",
      detail: `"${t.text.slice(0, 32)}" ${r1(size)} CSS px at ${cell.scale} % text, ${r1(t.size)} at 100 %`,
      prop: `${path}: step (a type ramp step, which the scale reaches), or a size multiplied by og.ui.theme().textScale`,
      cell: cellName(cell),
      rect: null,
    });
  }
  return out;
}


/** node:fs, reached when a frame is read rather than imported: a game type-checks its playtests, which import this module, without node's declarations (as png.ts reaches node:zlib). */
function fs(): { existsSync(path: string): boolean; readFileSync(path: string): Uint8Array } {
  return (globalThis as unknown as { process: { getBuiltinModule(id: string): ReturnType<typeof fs> } }).process.getBuiltinModule("node:fs");
}

/** What a playtest's run offers (PlaytestRun's members this reads). */
interface RunFiles {
  readonly files: readonly string[];
  json<T = unknown>(file: string): T;
}

/**
 * The checker over a playtest's frame: the script took `dump_ui:<name>.uicheck.json`
 * (the run saved `<name>.uiframe.json` beside it, og run's native host).
 * Rules in `skip` are left out.
 */
export function checkUi(run: RunFiles, name: string, opts: { cell?: Partial<UiCell>; skip?: readonly string[] } = {}): UiFinding[] {
  const frame = run.json<UiFrameSnapshot>(`${name}.uiframe.json`);
  const cell: UiCell = { screen: name, breakpoint: frame.viewport.breakpoint, locale: "", style: frame.style, scale: 100, highContrast: frame.viewport.highContrast, ...opts.cell };
  return checkFrame(frame, cell, { skip: opts.skip ?? [] });
}

/**
 * The measures of a playtest's frame, as `checkUi` reads it. For contrast
 * the script also took `screenshot:<name>.png` at the same time and `dir`
 * is the run's output directory (PlaytestRun has no path).
 */
export function measureUi(run: RunFiles, name: string, opts: { cell?: Partial<UiCell>; dir?: string } = {}): UiMeasure[] {
  const frame = run.json<UiFrameSnapshot>(`${name}.uiframe.json`);
  const png = opts.dir ? `${opts.dir}/${name}.png` : "";
  const image = png && fs().existsSync(png) ? decodePng(new Uint8Array(fs().readFileSync(png))) : null;
  const cell: UiCell = { screen: name, breakpoint: frame.viewport.breakpoint, locale: "", style: frame.style, scale: 100, highContrast: frame.viewport.highContrast, ...opts.cell };
  return measureFrame(frame, cell, { image });
}

// ── pixels ─────────────────────────────────────────────────────────────────
