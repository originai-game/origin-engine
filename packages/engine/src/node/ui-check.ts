// `og inspect ui` & `checkUi()`: zero-guesswork rule engine over
// canonical `UiFacts` (`crates/og-api/api/ui_facts.rs`).
//
// Engine Rust code emits pure objective facts only; all finding derivations and
// modern TSX repair hints (`fix`) live strictly here outside the engine.

import { decodePng, type Image } from "./png.ts";
import {
  PICTURES,
  RULES,
  type Rect4,
  type UiCell,
  type UiDump,
  type UiElementDump,
  type UiElementFact,
  type UiFacts,
  type UiFinding,
  type UiFrameSnapshot,
  type UiMeasure,
  type UiTextLineFact,
} from "./ui-check/schema.ts";
import { padFindings, padGraph } from "./ui-check/navigation.ts";
import { laidRun, textBoxes } from "./ui-check/pixels.ts";
import { cellName } from "./ui-check/report.ts";

export { RULES } from "./ui-check/schema.ts";
export type {
  Rect4,
  RuleStatus,
  UiCell,
  UiDump,
  UiElementDump,
  UiElementFact,
  UiFacts,
  UiFinding,
  UiFindingAt,
  UiFrameSnapshot,
  UiFrameStats,
  UiMeasure,
  UiMotionFact,
  UiRule,
  UiScrollFact,
  UiTextLineFact,
  UiTextOverflowPolicy,
} from "./ui-check/schema.ts";
export { neighbour, padFindings, padGraph } from "./ui-check/navigation.ts";
export { luminance, median, pct, textBoxes, type TextBox } from "./ui-check/pixels.ts";
export { cellName, formatText, measureExtremes, mergeFindings, designText, plainText, touchText } from "./ui-check/report.ts";
export { screensFromHelp, screensFromPlaytest } from "./ui-check/screens.ts";

/** Interactive ARIA roles operated by pointer, keyboard, or gamepad. */
const INTERACTIVE = new Set([
  "button",
  "link",
  "checkbox",
  "radio",
  "switch",
  "slider",
  "textbox",
  "combobox",
  "option",
  "tab",
  "spinbutton",
  "menuitem",
]);

/** The least a finger reaches of a control, across (og-ui's `TOUCH_TARGET`). */
const TOUCH_TARGET = 44;

/** Composite widgets focused as one stop that move an internal cursor. */
const COMPOSITES = new Set(["listbox", "grid", "tree", "radiogroup", "spinbutton"]);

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

/** Linear to sRGB, 0 to 1. */
const srgb = (v: number) => (v <= 0.0031308 ? v * 12.92 : 1.055 * v ** (1 / 2.4) - 0.055);
/** Matches two opaque linear RGBA fills within ~2/255 per sRGB channel. */
const near = (a: number[], b: number[]) =>
  (a[3] ?? 1) >= 0.95 &&
  [0, 1, 2].reduce((n, k) => n + Math.abs(srgb(a[k]!) - srgb(b[k]!)), 0) < 0.025;

export interface CheckOptions {
  /** Rules to leave out. */
  skip?: readonly string[];
}

export interface MeasureOptions {
  /** Rendered frame in device pixels, for pixel contrast where analytic contrast is null. */
  image?: Image | null;
}

/** Each element's probe path. */
export function elementPaths(f: Pick<UiFrameSnapshot, "elements" | "a11y"> | Pick<UiFacts, "elements">): string[] {
  const out: string[] = [];
  for (const [i, e] of f.elements.entries()) {
    if ("path" in e && e.path !== undefined) {
      out.push(e.path);
      continue;
    }
    const dump = e as UiElementDump;
    let parent = "";
    if (dump.parent) {
      for (let j = i - 1; j >= 0; j--) {
        if ((f.elements[j] as UiElementDump).id === dump.parent) {
          parent = out[j]!;
          break;
        }
      }
    }
    out.push(parent ? `${parent}/${dump.id}` : dump.id);
  }
  return out;
}

function isUiFacts(input: UiFacts | UiFrameSnapshot): input is UiFacts {
  return "textLines" in input && "primarySwatches" in input;
}

/** A box the probe tells: x, y, width, height. */
const rect4 = (v: unknown): Rect4 | null => (Array.isArray(v) && v.length === 4 ? (v as unknown as Rect4) : null);

/** Normalizes a `NativeUiFrame` snapshot into canonical `UiFacts` without legacy heuristics. */
export function normalizeToUiFacts(frame: UiFacts | UiFrameSnapshot): UiFacts {
  if (isUiFacts(frame)) return frame;
  const paths = elementPaths(frame);
  const focusSet = new Set(frame.a11y.focusOrder);
  const modalPaths = frame.elements
    .map((e, i) => (e.modal || (e.detail?.modal === true) ? paths[i]! : null))
    .filter((p): p is string => p !== null);
  const statedPaths = new Set(frame.motion.filter((m) => m.states.length > 0).map((m) => m.path));

  const elements: UiElementFact[] = frame.elements.map((e, i) => {
    const path = paths[i]!;
    const cls = typeof e.detail?.class === "string" ? e.detail.class : "";
    const style = typeof e.detail?.style === "string" ? e.detail.style : "";
    const modal = Boolean(e.modal ?? e.detail?.modal);
    const modalDepth = e.modalDepth ?? modalPaths.filter((mp) => within(path, mp)).length;
    const tag = e.kind ?? "view";
    const isVisual =
      e.isVisual ??
      Boolean(
        e.opaque ||
          e.detail?.frame ||
          e.text.trim().length > 0 ||
          tag === "text" ||
          tag === "image" ||
          tag === "icon" ||
          tag === "input" ||
          tag === "line" ||
          tag === "effect" ||
          /\b(bg-|border|ring|shadow|nine-|material-)/.test(cls) ||
          /background|border/.test(style),
      );
    const isTouchControl = e.detail?.touchControl === true;
    const focusable = e.focusable ?? (focusSet.has(path) || (e.states?.includes("focused") ?? false));
    const hasInteractiveFeedback =
      e.hasInteractiveFeedback ??
      Boolean(
        e.detail?.press === true ||
          statedPaths.has(path) ||
          /\b(hover|active|focus|focus-visible|pressed):/.test(cls),
      );
    const hasTooltip = e.hasTooltip ?? Boolean(e.name && e.name !== e.text);
    const textOverflow =
      e.textOverflow ??
      (/\b(truncate|text-ellipsis)\b/.test(cls)
        ? "ellipsis"
        : /\btext-fit\b/.test(cls)
          ? "fitShrink"
          : /\b(text-clip|overflow-hidden)\b/.test(cls)
            ? "clip"
            : "wrap");
    const vis: Rect4 = [e.x, e.y, e.x + e.width, e.y + e.height];
    return {
      id: Number(e.id) || 0,
      parent: Number(e.parent) || 0,
      path,
      tag,
      layer: typeof e.detail?.layer === "string" ? e.detail.layer : "hud",
      modal,
      modalDepth,
      role: e.role ?? "",
      name: e.name ?? "",
      agentId: "",
      rect: [e.x, e.y, e.width, e.height],
      bounds: rect4(e.detail?.bounds) ?? vis,
      visible: vis,
      clip: rect4(e.detail?.clip),
      clipped: Boolean(e.clipped),
      scrollable: tag === "scroll",
      inFlow: true,
      allowOverlap: false,
      opening: typeof e.detail?.opening === "string" ? e.detail.opening : "",
      isVisual,
      draws: e.detail?.draws !== false,
      isTouchControl,
      pointerOnly: e.detail?.pointerOnly === true,
      grows: e.detail?.grows === true,
      hasInteractiveFeedback,
      hasTooltip,
      disabled: Boolean(e.disabled),
      focusable,
      focused: e.states?.includes("focused") ?? false,
      states: e.states ?? [],
      occludedBy: null,
      textOverflow,
      textRaw: e.text,
    };
  });

  const byPath = new Map(elements.map((e) => [e.path, e]));
  // Whether a text's box is trimmed to its cap height and baseline (`text-trim`, inherited; `text-trim-none` ends it).
  const classOf = new Map(frame.elements.map((e, i) => [paths[i]!, typeof e.detail?.class === "string" ? e.detail.class.split(/\s+/) : []]));
  const trimmed = (path: string): boolean => {
    for (let p = path; p !== ""; p = p.slice(0, Math.max(0, p.lastIndexOf("/")))) {
      const cls = classOf.get(p) ?? [];
      if (cls.includes("text-trim-none")) return false;
      if (cls.includes("text-trim") || cls.includes("text-box-trim")) return true;
    }
    return false;
  };
  const textLines: UiTextLineFact[] = [];
  const lineIdxByPath = new Map<string, number>();
  for (const t of frame.texts) {
    const srcPath = t.source?.path;
    if (!srcPath) continue;
    const el = byPath.get(srcPath);
    const idx = lineIdxByPath.get(srcPath) ?? 0;
    lineIdxByPath.set(srcPath, idx + 1);
    const overflowX = el ? Math.max(0, t.bounds[2] - el.rect[2]) : 0;
    // A trimmed box ends at the baseline: the descent under it (0.3 em at most) is the trim, not text out of its box.
    const descent = trimmed(srcPath) ? 0.3 * t.size : 0;
    const overflowY = el ? Math.max(0, t.bounds[1] + t.bounds[3] - (el.rect[1] + el.rect[3]) - descent) : 0;
    const raw = el?.textRaw ?? t.text;
    const ellipsisDrawn = /(…|\.\.\.)$/.test(t.text.trim()) && !/(…|\.\.\.)$/.test(raw.trim());
    const truncated = ellipsisDrawn || (el?.textOverflow === "ellipsis" && overflowX > 1);
    textLines.push({
      sourcePath: srcPath,
      lineIndex: idx,
      sourceText: raw,
      laidText: t.text,
      truncated,
      overflowUnclipped: [overflowX, overflowY],
      brokenWords: [],
      baseFontSize: t.size,
      drawnFontSize: t.size,
      bounds: t.bounds,
      clip: t.clip,
      inkSrgb: [
        Math.round(srgb(t.color[0] ?? 1) * 255),
        Math.round(srgb(t.color[1] ?? 1) * 255),
        Math.round(srgb(t.color[2] ?? 1) * 255),
        Math.round((t.color[3] ?? 1) * 255),
      ],
      halo: null,
      contrastRatio: null,
    });
  }

  return {
    tick: 0,
    viewport: frame.viewport,
    style: frame.style,
    contrast: frame.contrast,
    sounds: frame.sounds,
    primarySwatches: frame.primary,
    elements,
    textLines,
    overlaps: frame.overlaps,
    fills: frame.fills,
    scrolls: (frame.scrolls ?? []).map((s) => ({
      path: s.path,
      rect: s.rect,
      offsetX: 0,
      offsetY: s.offsetY,
      viewWidth: s.rect[2],
      viewHeight: s.viewHeight,
      contentWidth: s.rect[2],
      contentHeight: s.contentHeight,
    })),
    a11y: frame.a11y,
    motion: frame.motion.map((m) => ({
      path: m.path,
      activeStates: m.states.filter(([, st]) => st === "on").map(([k]) => k),
      trackedStates: m.states.map(([k]) => k),
      hasEnter: false,
      hasExit: false,
      settling: false,
    })),
    stats: {
      elements: frame.stats.elements,
      opsApplied: frame.stats.rebuilt,
      laidOutNodes: frame.stats.laidOut,
      layoutPasses: frame.stats.laidOut > 0 ? 1 : 0,
      paintQuads: frame.draws,
      retabled: false,
      filterLayers: 0,
      atlasPages: 0,
      frameMs: 0,
      layoutMs: 0,
    },
    warnings: frame.warnings,
  };
}

/** Zero-guesswork v2 findings checker over canonical `UiFacts` (deriving all `fix` hints here). */
export function checkUiFacts(facts: UiFacts, cell: UiCell, opts: CheckOptions = {}): UiFinding[] {
  const out: UiFinding[] = [];
  const skip = new Set(opts.skip ?? []);
  const where = cellName(cell);
  const v = facts.viewport;
  const byPath = new Map(facts.elements.map((e) => [e.path, e]));
  const add = (rule: string, x: Omit<UiFinding, "rule" | "cells" | "at"> & { rect?: Rect4 | null }) => {
    if (skip.has(rule)) return;
    const e = byPath.get(x.paths[0] ?? "");
    const rect = x.rect !== undefined ? x.rect : e ? e.rect : null;
    const measure = {
      ...(x.value === undefined ? {} : { value: x.value }),
      ...(x.unit === undefined ? {} : { unit: x.unit }),
    };
    out.push({
      rule,
      paths: x.paths,
      measured: x.measured,
      prop: x.prop,
      fix: x.fix,
      cells: [where],
      ...measure,
      at: [
        {
          cell: where,
          viewport: [v.width, v.height],
          rect: rect && (rect.map(r1) as Rect4),
          ...(x.value === undefined ? {} : { value: x.value }),
        },
      ],
    });
  };
  const pseudo = cell.locale === "pseudo" ? " under the pseudo-locale" : "";

  // 1. Overlaps (outermost pairs).
  const pairs = [...facts.overlaps].sort(
    (a, b) => a.path.split("/").length + a.other.split("/").length - (b.path.split("/").length + b.other.split("/").length),
  );
  const listed: Array<{ path: string; other: string }> = [];
  for (const o of pairs) {
    if (
      listed.some(
        (l) =>
          (within(o.path, l.path) && within(o.other, l.other)) ||
          (within(o.path, l.other) && within(o.other, l.path)),
      )
    ) {
      continue;
    }
    listed.push(o);
    add("overlap", {
      paths: [o.path, o.other],
      rect: o.rect,
      value: r1(o.rect[2] * o.rect[3]),
      unit: "CSS px²",
      measured: `${r1(o.rect[2])}×${r1(o.rect[3])} CSS px overlap at ${r1(o.rect[0])},${r1(o.rect[1])}${o.inFlow ? " (content in sibling flow areas)" : ""}${pseudo}`,
      prop: o.inFlow ? `${o.path}: flex/grid gap, wrap or container size` : `${o.path}: position / insets`,
      fix: o.inFlow
        ? `give sibling flow items room at ${v.breakpoint} (gap/wrap/overflow), or add data-og-overlap if intentional`
        : `adjust placement/insets of ${o.path} relative to ${o.other} at ${v.breakpoint}, or add data-og-overlap if intentional`,
    });
  }

  // 2. Text truncation & cut/unclipped overflow (directly from UiTextLineFact).
  for (const line of facts.textLines) {
    if (!/[\p{L}\p{N}]/u.test(line.laidText || line.sourceText)) continue;
    const el = byPath.get(line.sourcePath);
    const [, , w, h] = line.bounds;
    const shown = intersect(line.bounds, line.clip);
    if (el?.clipped && (shown[2] <= 0 || shown[3] <= 0)) continue;
    const cutX = w - Math.max(0, shown[2]);
    const cutY = h - Math.max(0, shown[3]);
    const [overX, overY] = line.overflowUnclipped;
    const policy = el?.textOverflow ?? "wrap";
    const intentionalClip = cutY <= h * 0.3 && (policy === "clip" || policy === "ellipsis") && cutX > 1;

    if (!el?.clipped && !intentionalClip && (cutX > 1 || cutY > h * 0.3 || overX > 1.5 || overY > 1.5)) {
      const parts = [
        cutX > 1 ? `${r1(cutX)} CSS px clipped horizontally` : "",
        cutY > h * 0.3 ? `${r1(cutY)} of ${r1(h)} CSS px clipped vertically` : "",
        overX > 1.5 ? `${r1(overX)} CSS px unclipped X overflow` : "",
        overY > 1.5 ? `${r1(overY)} CSS px unclipped Y overflow` : "",
      ].filter(Boolean);
      add("text-cut", {
        paths: [line.sourcePath],
        rect: line.bounds,
        value: r1(Math.max(cutX, cutY, overX, overY)),
        unit: "CSS px",
        measured: `"${line.laidText.slice(0, 32)}": ${parts.join(", ")}${pseudo}`,
        prop: `${line.sourcePath}: class width / wrap / truncate / text-fit`,
        fix: "widen container, allow wrapping, use text-fit, or truncate with <Tooltip>",
      });
    }

    if (line.truncated && !(el?.hasTooltip ?? false)) {
      add("text-truncated", {
        paths: [line.sourcePath],
        rect: line.bounds,
        measured: `"${line.sourceText.slice(0, 40)}" truncated to "${line.laidText.slice(0, 40)}" without tooltip${pseudo}`,
        prop: `${line.sourcePath}: <Tooltip> / text-fit / container width`,
        fix: "add <Tooltip> or text-fit / widen container",
      });
    }
  }

  // Content past the opening it stands in, on the picture's frame. (What a hole cuts is text-cut's.)
  for (const opening of facts.elements) {
    if (opening.opening === "" || area(opening.rect) <= 0) continue;
    const past = (r: Rect4) => {
      const [x, y, w, h] = opening.rect;
      return Math.max(x - r[0], y - r[1], r[0] + r[2] - (x + w), r[1] + r[3] - (y + h));
    };
    const spills = [
      // A text's words, not its box: a line may stand in a wider one.
      ...facts.textLines.filter((l) => within(l.sourcePath, opening.path) && !byPath.get(l.sourcePath)?.clipped).map((l) => ({ path: l.sourcePath, rect: l.bounds, what: `"${l.laidText.slice(0, 32)}"` })),
      ...facts.elements
        .filter((e) => e.path !== opening.path && within(e.path, opening.path) && e.isVisual && e.tag !== "text" && !e.clipped)
        .map((e) => ({ path: e.path, rect: e.rect, what: e.name || e.tag })),
    ].map((s) => ({ ...s, by: past(s.rect) })).filter((s) => s.by > 1);
    const worst = spills.sort((a, b) => b.by - a.by)[0];
    if (!worst) continue;
    add("over-frame", {
      paths: [worst.path, opening.path],
      rect: worst.rect,
      value: r1(worst.by),
      unit: "CSS px",
      measured: `${worst.what} runs ${r1(worst.by)} CSS px past the opening "${opening.opening}" (${r1(opening.rect[2])}×${r1(opening.rect[3])} CSS px)${pseudo}`,
      prop: `${worst.path}: text-fit / size, or the opening in the skin's art`,
      fix: "fit the content (text-fit, a smaller step), draw the Plate larger, or correct the opening after og inspect openings",
    });
  }

  // 3. Offscreen layout warnings.
  for (const w of facts.warnings) {
    const m = /^'([^']+)' is laid out (\d+) px past the (\d+x\d+) screen/.exec(w);
    if (m) {
      add("offscreen", {
        paths: [m[1]!],
        value: Number(m[2]),
        unit: "CSS px",
        measured: `${m[2]} CSS px past the ${m[3]} screen${pseudo}`,
        prop: `${m[1]}: layout size or <Scroll> container`,
        fix: "fit within the viewport or place inside <Scroll>",
      });
    }
  }

  // A picture or a text the screen's edge cuts: its box reaches past the screen, and nothing before the edge clips it.
  const scrollers = facts.elements.filter((e) => e.scrollable).map((e) => e.path);
  for (const el of facts.elements) {
    if (!el.clipped || !el.clip || scrollers.some((p) => within(el.path, p)) || (el.tag !== "image" && el.tag !== "text")) continue;
    const [x, y, w, h] = el.bounds;
    const past = [
      el.clip[0] <= 0 ? -x : 0,
      el.clip[1] <= 0 ? -y : 0,
      el.clip[0] + el.clip[2] >= v.width ? x + w - v.width : 0,
      el.clip[1] + el.clip[3] >= v.height ? y + h - v.height : 0,
    ];
    const most = Math.max(...past);
    if (most <= 2 || el.rect[2] * el.rect[3] >= 0.9 * v.width * v.height) continue;
    add("offscreen", {
      paths: [el.path],
      rect: el.rect,
      value: r1(most),
      unit: "CSS px",
      measured: `${el.tag === "text" ? `"${(el.textRaw ?? "").slice(0, 32)}"` : "a picture"} ${r1(w)}×${r1(h)} CSS px, cut ${r1(most)} px past the ${["left", "top", "right", "bottom"][past.indexOf(most)]} edge of the ${v.width}×${v.height} screen`,
      prop: `${el.path}: width / place`,
      fix: "size it for this screen (max-w-full, phone: and phone-portrait: classes)",
    });
  }

  // 4. Safe area & shell covered region: ONLY visual or focusable elements (pure layout <View> ignored).
  const [sl, st, sr, sb] = v.safeArea;
  const safe: Rect4 = [sl, st, v.width - sl - sr, v.height - st - sb];
  const surface = v.width * v.height;
  const placed = new Set<string>();
  for (const el of facts.elements) {
    if (!el.isVisual && !el.focusable) continue;
    const r = el.rect;
    if (r[2] * r[3] <= 0 || r[2] * r[3] >= 0.9 * surface || el.clipped) continue;
    if ([...placed].some((p) => within(el.path, p))) continue;

    const inside = intersect(r, safe);
    const outside = area(r) - Math.max(0, inside[2]) * Math.max(0, inside[3]);
    if (outside > 1) {
      placed.add(el.path);
      add("safe-area", {
        paths: [el.path],
        rect: r,
        value: r1(outside),
        unit: "CSS px²",
        measured: `${r1(outside)} CSS px² outside the safe area (${safe.map(r1).join(", ")})`,
        prop: `${el.path}: insets / padding`,
        fix: "inset with p-hud / p-safe or wrap the screen in <SafeFrame>",
      });
    }
    const c = v.covered;
    if (c[2] > 0 && c[3] > 0) {
      const under = intersect(r, c);
      if (under[2] > 0.5 && under[3] > 0.5) {
        add("covered", {
          paths: [el.path],
          rect: under,
          measured: `${r1(under[2])}×${r1(under[3])} CSS px under shell covered rect ${c.map(r1).join(", ")}`,
          prop: `${el.path}: placement`,
          fix: "inset with p-hud / p-safe (or <SafeFrame>) to clear Viewport.covered",
        });
      }
    }
  }

  // 5. Focus reach & trap isolated to the active top modal depth (excluding touch controls).
  const topModalDepth = facts.elements.reduce((m, e) => Math.max(m, e.modalDepth), 0);
  const walked = facts.a11y.navigation !== false;
  const order = facts.a11y.focusOrder;
  const nodes = !walked
    ? []
    : order
        .map((p) => facts.a11y.nodes.find((n) => n.path === p))
        .filter((n): n is NonNullable<typeof n> => {
          if (!n || n.states.includes("offscreen")) return false;
          const el = byPath.get(n.path);
          return !el || (el.modalDepth === topModalDepth && !el.isTouchControl);
        });
  if (nodes.length > 0) {
    const start = Math.max(0, nodes.findIndex((n) => n.path === facts.a11y.focused));
    const scrolls = facts.scrolls.map((s) => s.path);
    const views = nodes.map((n) => {
      const el = byPath.get(n.path);
      const scroller =
        scrolls
          .filter((sp) => within(n.path, sp) && sp !== n.path)
          .sort((a, b) => b.length - a.length)[0] ?? "";
      return { shown: el ? el.rect : null, scroller };
    });
    for (const p of padFindings(padGraph(nodes.map((n) => n.rect), views), start)) {
      const n = nodes[p.index]!, from = nodes[start]!.path;
      if (p.rule === "focus-reach") {
        add("focus-reach", {
          paths: [n.path, from],
          measured: `no pad direction leads from ${from} to ${n.path}`,
          prop: `${n.path}: layout alignment`,
          fix: "align controls in rows/columns reachable by d-pad or set default focus",
        });
      } else {
        add("focus-trap", {
          paths: [n.path],
          measured: `no pad path leads from ${n.path} back to ${from}`,
          prop: `${n.path}: layout alignment`,
          fix: "ensure d-pad navigation forms a strongly connected graph",
        });
      }
    }
  }
  const reach = new Set(order);
  const composites = facts.a11y.nodes
    .filter((n) => COMPOSITES.has(n.role) && reach.has(n.path))
    .map((n) => n.path);
  for (const n of facts.a11y.nodes) {
    if (!walked || !INTERACTIVE.has(n.role) || n.states.includes("disabled") || n.states.includes("offscreen") || reach.has(n.path)) {
      continue;
    }
    const el = byPath.get(n.path);
    if (el && (el.modalDepth < topModalDepth || el.isTouchControl || el.pointerOnly)) continue;
    if (composites.some((c) => c !== n.path && within(n.path, c))) continue;
    add("focus-reach", {
      paths: [n.path],
      measured: "interactive element is not focusable by keyboard/gamepad",
      prop: `${n.path}: tabIndex / focusable`,
      fix: "use <Button> or set focusable/tabIndex so keyboard and gamepad can reach it",
    });
  }

  // 6. Interactive feedback & style sounds.
  const heard = (ev: string) => facts.sounds[ev] === true || (ev === "focus" && facts.sounds.hover === true);
  if (facts.style !== "") {
    for (const ev of ["hover", "focus", "press"]) {
      if (!heard(ev)) {
        add("feedback", {
          paths: ["(style)"],
          measured: `style ${facts.style} has no ${ev} sound`,
          prop: `style sounds.${ev}`,
          fix: `configure a ${ev} sound on the active style pack`,
        });
      }
    }
  }
  for (const el of facts.elements) {
    if (el.modalDepth < topModalDepth) continue;
    // What draws nothing has nothing to answer a press with.
    if (!el.focusable || el.disabled || !el.draws || el.isTouchControl || el.hasInteractiveFeedback) continue;
    add("feedback", {
      paths: [el.path],
      rect: el.rect,
      measured: `focusable ${el.role || el.tag} has no hover:/active: visual feedback`,
      prop: `${el.path}: class hover:/active: utilities`,
      fix: "add hover:/active: utilities or use <Button>",
    });
  }

  return out;
}

/** Measures numeric UI facts directly from canonical `UiFacts`. */
export function measureUiFacts(facts: UiFacts, cell: UiCell, opts: MeasureOptions = {}): UiMeasure[] {
  const out: UiMeasure[] = [];
  const where = cellName(cell);
  const v = facts.viewport;
  const byPath = new Map(facts.elements.map((e) => [e.path, e]));
  const add = (measure: string, x: Omit<UiMeasure, "measure" | "cell" | "rect"> & { rect?: Rect4 | null }) => {
    const e = byPath.get(x.paths[0] ?? "");
    const rect = x.rect !== undefined ? x.rect : e ? e.rect : null;
    out.push({
      measure,
      paths: x.paths,
      value: x.value,
      unit: x.unit,
      detail: x.detail,
      prop: x.prop,
      cell: where,
      rect: rect && (rect.map(r1) as Rect4),
    });
  };

  // Text sizes & analytic WCAG contrast.
  for (const line of facts.textLines) {
    if (!/[\p{L}\p{N}]/u.test(line.laidText || line.sourceText)) continue;
    add("text-size", {
      paths: [line.sourcePath],
      rect: line.bounds,
      value: r1(line.drawnFontSize),
      unit: "CSS px",
      detail: `"${line.laidText.slice(0, 32)}" at ${v.width}×${v.height}${v.coarsePointer ? " on touch" : ""}`,
      prop: `${line.sourcePath}: text-* utility`,
    });
    if (line.contrastRatio !== null) {
      add("contrast", {
        paths: [line.sourcePath],
        rect: line.bounds,
        value: r1(line.contrastRatio),
        unit: ":1",
        detail: `"${line.laidText.slice(0, 32)}" (analytic over opaque UI fill)`,
        prop: "ink and layer fill tokens",
      });
    }
  }

  // Touch target sizes on coarse pointers.
  if (v.coarsePointer) {
    for (const el of facts.elements) {
      if (!INTERACTIVE.has(el.role) || el.disabled || el.clipped) continue;
      // What a finger reaches, which for a small button is more than what is drawn.
      const [w, h] = [el.rect[2], el.rect[3]].map((v) => (el.grows ? Math.max(v, TOUCH_TARGET) : v)) as [number, number];
      const drawn = `${r1(el.rect[2])}×${r1(el.rect[3])}`;
      add("touch-target", {
        paths: [el.path],
        rect: el.rect,
        value: r1(Math.min(w, h)),
        unit: "CSS px",
        detail: w === el.rect[2] && h === el.rect[3] ? `${drawn} CSS px` : `${r1(w)}×${r1(h)} CSS px, drawn ${drawn}`,
        prop: `${el.path}: min-w / min-h / padding`,
      });
    }
  }

  // Pixel contrast fallback when a rendered image is provided.
  if (opts.image) {
    const scale = opts.image.width / v.width;
    const legacyEls: UiElementDump[] = facts.elements.map((e) => ({
      id: String(e.id),
      parent: String(e.parent),
      path: e.path,
      kind: e.tag,
      disabled: e.disabled,
      clipped: e.clipped,
      text: e.textRaw,
      role: e.role,
      name: e.name,
      states: e.states,
      x: e.rect[0],
      y: e.rect[1],
      width: e.rect[2],
      height: e.rect[3],
    }));
    const scaled: UiDump = {
      tick: facts.tick,
      elements: legacyEls.map((e) => ({
        ...e,
        x: e.x * scale,
        y: e.y * scale,
        width: e.width * scale,
        height: e.height * scale,
      })),
    };
    const srgbToLinear = (c: number): number => {
      const s = Math.max(0, Math.min(1, c / 255));
      return s <= 0.04045 ? s / 12.92 : ((s + 0.055) / 1.055) ** 2.4;
    };
    const textsForPixels = facts.textLines.map((l) => ({
      text: l.laidText,
      size: l.drawnFontSize,
      bounds: l.bounds,
      clip: l.clip,
      color: l.inkSrgb.map((c, idx) => (idx < 3 ? srgbToLinear(c) : c / 255)),
      source: { path: l.sourcePath, clipped: byPath.get(l.sourcePath)?.clipped ?? false },
    }));
    const high = cell.highContrast || v.highContrast || facts.contrast === "high";
    const laid = (n: number) => {
      const r = laidRun({ texts: textsForPixels }, legacyEls[n]!);
      return r && r !== "hidden" ? { ink: r.ink, box: r.box.map((val) => val * scale) as Rect4 } : r;
    };
    for (const b of textBoxes(opts.image, scaled, laid)) {
      const p = facts.elements[b.index]!.path;
      add("contrast", {
        paths: [p],
        value: b.contrast,
        unit: ":1",
        detail: `"${b.text.slice(0, 32)}"${high ? " in high contrast" : ""}`,
        prop: "the style's ink and layer tokens",
      });
    }
  }

  // Primary actions per modal depth (excluding touch controls).
  const primaries = new Map<number, string[]>();
  for (const el of facts.elements) {
    if (el.role !== "button" || el.disabled || el.isTouchControl) continue;
    const filled = facts.fills.some(
      (fl) => sameRect(fl.rect, el.rect) && facts.primarySwatches.some((p) => near(fl.color, p)),
    );
    if (!filled) continue;
    primaries.set(el.modalDepth, [...(primaries.get(el.modalDepth) ?? []), el.path]);
  }
  for (const [depth, ps] of primaries) {
    add("primary-actions", {
      paths: ps,
      rect: null,
      value: ps.length,
      unit: "buttons",
      detail: depth === 0 ? "in base layer" : `in modal depth ${depth}`,
      prop: "each <Button> tone/variant",
    });
  }

  // Frame element & paint quad counts.
  add("elements", {
    paths: ["(frame)"],
    rect: null,
    value: facts.stats.elements,
    unit: "elements",
    detail: `${facts.stats.paintQuads} paint quads`,
    prop: "screen structure (virtualise long lists inside <Scroll>)",
  });

  // Viewport area share covered by non-modal visual HUD elements (excluding full-screen backdrops).
  const vpArea = Math.max(1, v.width * v.height);
  const hudRects: Rect4[] = [];
  for (const el of facts.elements) {
    if (el.modalDepth > 0 || !el.isVisual || el.clipped) continue;
    const clipped = intersect(el.rect, [0, 0, v.width, v.height]);
    const a = area(clipped);
    if (a <= 0 || a / vpArea >= 0.9) continue;
    hudRects.push(clipped);
  }
  if (hudRects.length > 0) {
    // Exact sweep-line union area over screen-clamped HUD boxes so nested children never double-count.
    const xs = [...new Set(hudRects.flatMap((r) => [r[0], r[0] + r[2]]))].sort((a, b) => a - b);
    let covered = 0;
    for (let i = 0; i + 1 < xs.length; i++) {
      const x0 = xs[i]!, x1 = xs[i + 1]!;
      const dx = x1 - x0;
      if (dx <= 0) continue;
      const ys = hudRects
        .filter((r) => r[0] <= x0 && r[0] + r[2] >= x1)
        .map((r) => [r[1], r[1] + r[3]] as [number, number])
        .sort((a, b) => a[0] - b[0]);
      let hi = -Infinity;
      for (const [y0, y1] of ys) {
        if (y1 <= hi) continue;
        covered += dx * (y1 - Math.max(y0, hi));
        hi = y1;
      }
    }
    add("hud-coverage", {
      paths: ["(frame)"],
      rect: null,
      value: r1((covered / vpArea) * 100),
      unit: "%",
      detail: `${hudRects.length} visual HUD element(s) covering ${r1((covered / vpArea) * 100)}% of ${v.width}×${v.height}`,
      prop: "HUD dock sizing and compact modes",
    });
  }

  // Lowest measured WCAG contrast ratio across the frame.
  let minContrast: UiMeasure | null = null;
  for (const m of out) {
    if (m.measure === "contrast" && (minContrast === null || m.value < minContrast.value)) {
      minContrast = m;
    }
  }
  if (minContrast !== null) {
    add("min-contrast", {
      paths: minContrast.paths,
      rect: minContrast.rect,
      value: minContrast.value,
      unit: ":1",
      detail: `minimum across frame: ${minContrast.detail}`,
      prop: minContrast.prop,
    });
  }
  return out;
}

/** Checks either canonical `UiFacts` or a `UiFrameSnapshot`. */
export function checkFrame(frame: UiFacts | UiFrameSnapshot, cell: UiCell, opts: CheckOptions = {}): UiFinding[] {
  return checkUiFacts(normalizeToUiFacts(frame), cell, opts);
}

/** Measures either canonical `UiFacts` or a `UiFrameSnapshot`. */
export function measureFrame(frame: UiFacts | UiFrameSnapshot, cell: UiCell, opts: MeasureOptions = {}): UiMeasure[] {
  return measureUiFacts(normalizeToUiFacts(frame), cell, opts);
}

/** Text-scale measure comparing 100 % baseline vs scaled frame. */
export function measureScale(
  baseFrame: UiFacts | UiFrameSnapshot,
  scaledFrame: UiFacts | UiFrameSnapshot,
  cell: UiCell,
): UiMeasure[] {
  if (cell.scale === 100) return [];
  const base = normalizeToUiFacts(baseFrame);
  const scaled = normalizeToUiFacts(scaledFrame);
  const out: UiMeasure[] = [];
  const left = new Map<string, number[]>();
  for (const l of scaled.textLines) {
    const key = `${l.sourcePath}\u0000${l.sourceText}`;
    left.set(key, [...(left.get(key) ?? []), l.drawnFontSize]);
  }
  const seen = new Set<string>();
  for (const l of base.textLines) {
    if (!/[\p{L}\p{N}]/u.test(l.laidText || l.sourceText) || l.drawnFontSize <= 0) continue;
    const key = `${l.sourcePath}\u0000${l.sourceText}`;
    const size = left.get(key)?.shift();
    if (size === undefined || seen.has(key)) continue;
    seen.add(key);
    out.push({
      measure: "text-scale",
      paths: [l.sourcePath],
      value: Math.round((100 * size) / l.drawnFontSize),
      unit: "%",
      detail: `"${l.laidText.slice(0, 32)}" ${r1(size)} CSS px at ${cell.scale} % text, ${r1(l.drawnFontSize)} at 100 %`,
      prop: `${l.sourcePath}: type-scale utility`,
      cell: cellName(cell),
      rect: null,
    });
  }
  return out;
}

function fs(): { existsSync(path: string): boolean; readFileSync(path: string): Uint8Array } {
  return (globalThis as unknown as { process: { getBuiltinModule(id: string): ReturnType<typeof fs> } }).process.getBuiltinModule("node:fs");
}

interface RunFiles {
  readonly files: readonly string[];
  json<T = unknown>(file: string): T;
}

/** Playtest checker consuming `<name>.uiframe.json` (`UiFacts` or `UiFrameSnapshot`). */
export function checkUi(run: RunFiles, name: string, opts: { cell?: Partial<UiCell>; skip?: readonly string[] } = {}): UiFinding[] {
  const frame = run.json<UiFacts | UiFrameSnapshot>(`${name}.uiframe.json`);
  const cell: UiCell = {
    screen: name,
    breakpoint: frame.viewport.breakpoint,
    locale: "",
    style: frame.style,
    scale: 100,
    highContrast: frame.viewport.highContrast,
    ...opts.cell,
  };
  return checkFrame(frame, cell, { skip: opts.skip ?? [] });
}

/** Playtest measures consuming `<name>.uiframe.json` and optional `<name>.png`. */
export function measureUi(run: RunFiles, name: string, opts: { cell?: Partial<UiCell>; dir?: string } = {}): UiMeasure[] {
  const frame = run.json<UiFacts | UiFrameSnapshot>(`${name}.uiframe.json`);
  const png = opts.dir ? `${opts.dir}/${name}.png` : "";
  const image = png && fs().existsSync(png) ? decodePng(new Uint8Array(fs().readFileSync(png))) : null;
  const cell: UiCell = {
    screen: name,
    breakpoint: frame.viewport.breakpoint,
    locale: "",
    style: frame.style,
    scale: 100,
    highContrast: frame.viewport.highContrast,
    ...opts.cell,
  };
  return measureFrame(frame, cell, { image });
}
