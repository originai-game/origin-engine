// ── what the checker reads ─────────────────────────────────────────────────

/** [x, y, width, height], CSS px. */
export type Rect4 = [number, number, number, number];

/** One element as the probe's `dump_ui` lists it. */
export interface UiElementDump {
  id: string;
  parent: string;
  /** The probe's exact path; older dumps omit it. */
  path?: string;
  kind?: string;
  disabled?: boolean;
  clipped?: boolean;
  text: string;
  role?: string;
  name?: string;
  states?: string[];
  /** Authored engine policy, not inferred from clipping or animation. */
  textOverflow?: "clip" | "ellipsis" | "-og-scroll";
  textScrollActive?: boolean;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** What `dump_ui` writes. */
export interface UiDump {
  tick: number;
  /** The surface the CSS-pixel bounds are on (dpr: device pixels per CSS pixel). */
  surface?: { width: number; height: number; dpr: number } | null;
  /** The configured UI style's name: "" is the engine's default style. */
  style?: string | null;
  elements: UiElementDump[];
}

/** The native host's reading of a laid-out frame (crates/og-host-node/src/ui_check.rs). */
export interface UiFrameSnapshot {
  viewport: {
    width: number;
    height: number;
    dpr: number;
    /** left, top, right, bottom. */
    safeArea: [number, number, number, number];
    coarsePointer: boolean;
    highContrast: boolean;
    reducedMotion: boolean;
    /** The host's own control (the player shell's Back); zero size: none. */
    covered: Rect4;
    breakpoint: string;
  };
  /** The configured style's name ("": the default style). */
  style: string;
  contrast: "standard" | "high";
  /** The style's event sounds, by event (hover, focus, press, open, close, success, error): whether one is set. */
  sounds: Record<string, boolean>;
  /** The palette's primary, primary hover and primary active, linear RGBA. */
  primary: number[][];
  elements: UiElementDump[];
  overlaps: Array<{ path: string; other: string; rect: Rect4; inFlow: boolean }>;
  /** Paths of the elements whose props say dense (a dense HUD's readouts, §15.2), each covering its subtree. */
  dense?: string[];
  /** Paths of the scroll containers that scroll sideways: a line their edge cuts across scrolls into view. */
  sideways?: string[];
  /** Scroll extents in CSS pixels, for complete state-sheet captures. */
  scrolls?: Array<{ path: string; rect: Rect4; offsetY: number; viewHeight: number; contentHeight: number }>;
  stats: { elements: number; rebuilt: number; laidOut: number; keptCommands: number };
  draws: number;
  /** Every drawn line of text: the string as drawn, its size and line box, and its clip. */
  texts: Array<{
    text: string; size: number; bounds: Rect4; clip: Rect4; color: number[];
    /** Emitting node, including nodes scrolled out of elements. Null path: a departed node. Older frames omit source. */
    source?: { path: string | null; clipped: boolean };
  }>;
  /** Solid and image fills of at least 8×8 CSS px, linear RGBA. */
  fills: Array<{ rect: Rect4; color: number[] }>;
  /**
   * What text can sit on: filled rectangles, UI-pass shapes and glass of at
   * least 8×8 CSS px, each [x, y, width, height, alpha] (older dumps: no
   * alpha, opaque). Text whose stack covers less than half is over the scene.
   */
  grounds?: number[][];
  /** The style's dimmed inks (inkMuted, inkFaint), linear RGBA: text in one is dimmed on purpose. */
  dimInks?: number[][];
  /** navigation: false when the screen took the pad itself (og.ui.setNavigation(false)); absent in older dumps: on. */
  a11y: { navigation?: boolean; focused: string; focusOrder: string[]; nodes: Array<{ path: string; role: string; states: string[]; rect: Rect4 }> };
  /** Elements that declare visual states, with each group's current state. */
  motion: Array<{ path: string; states: Array<[string, string]> }>;
  warnings: string[];
}

/** Where a frame was taken: the screen and the cell of the sheet. */
export interface UiCell {
  screen: string;
  breakpoint: string;
  /** The locale tag, `pseudo` for the pseudo-locale, "" for the game's own. */
  locale: string;
  /** The style the screen wore ("" the game's own). */
  style: string;
  /** The layout applied to this cell; absent or "" keeps the game's own. */
  layout?: string;
  /** Text scale, percent. */
  scale: number;
  /** Laid out in high-contrast mode. */
  highContrast: boolean;
  /** The state fixture it was put in (`og preview ui`); absent or "": the screen as it opens. */
  state?: string;
}

export interface UiFinding {
  rule: string;
  /** The element(s), by path (`Hud.top/Timer`). */
  paths: string[];
  /** What was found, with its numbers (`44×44 CSS px overlap`). */
  measured: string;
  /** The prop (or token) that sets it. */
  prop: string;
  /** A way to change it. */
  fix: string;
  /** The cells it was found in (`phonePortrait en`). */
  cells: string[];
  /** The number in the first cell, for the rules that have one (an overlap's or overflow's area or px). */
  value?: number;
  /** `value`'s unit: `CSS px`, `CSS px²`. */
  unit?: string;
  /** Each cell it was found in, with the box it was found at: one entry per cell, in the order of `cells`. */
  at?: UiFindingAt[];
}

/** Where a finding was found in one cell: what a reviewer draws a region from. */
export interface UiFindingAt {
  /** The cell's name, as in `cells`. */
  cell: string;
  /** The cell's viewport, CSS px (the captured frame's size: the check captures at DPR 1). */
  viewport: [number, number];
  /** The box, CSS px in that viewport: the overlap's rectangle, the text's line box, else the first path's element; null when the finding has no place (the style, the frame). */
  rect: Rect4 | null;
  /** The measured number in this cell (as `value`). */
  value?: number;
  /** The captured frame of the cell (`og inspect ui` fills it in; absent when the cell drew none). */
  frame?: string | null;
}

/**
 * A number read off one cell, held to no bar: `contrast` (a live text's
 * ratio on the drawn pixels, `:1`), `text-size` (a text's size, CSS px),
 * `touch-target` (a control's shorter side on a coarse pointer, CSS px),
 * `text-scale` (how large a text is drawn at the cell's text scale, as a
 * percentage of its size at 100 %), `primary-actions` (the buttons filled
 * with the palette's primary in one layer) and `elements` (the frame's
 * element count).
 */
export interface UiMeasure {
  measure: string;
  /** The element(s), by path; `(frame)` for the element count. */
  paths: string[];
  value: number;
  unit: string;
  /** What else reads with the number (the text, its box, dense, high contrast, the sizes at 100 % and at the scale). */
  detail: string;
  /** The prop (or token) that sets it. */
  prop: string;
  /** The cell it was read in. */
  cell: string;
  /** The box, CSS px in the cell's viewport, or null. */
  rect: Rect4 | null;
}

// ── the rules ──────────────────────────────────────────────────────────────

export type RuleStatus = "checked" | "partial" | "not checkable yet";

export interface UiRule {
  id: string;
  /** A fact the checker reports as a finding, or a number it reports as a measure. */
  kind: "finding" | "measure";
  /** docs/ui.md §6's words. */
  title: string;
  status: RuleStatus;
  /** For partial and not checkable rules: what is missing and which phase brings it. */
  note?: string;
}

export const RULES: readonly UiRule[] = [
  { id: "overlap", kind: "finding", title: "overlap (§6.2), across breakpoints and locales", status: "checked" },
  { id: "text-cut", kind: "finding", title: "text clipped without an ellipsis, or drawn past its box (at any text scale)", status: "checked" },
  { id: "text-truncated", kind: "finding", title: "text truncated with an ellipsis but without a tooltip", status: "checked" },
  { id: "offscreen", kind: "finding", title: "an interactive element laid out past the screen with nothing to scroll to it", status: "checked" },
  { id: "pseudo-overflow", kind: "finding", title: "overflow under the pseudo-locale (+40 % length, accents, brackets)", status: "checked" },
  { id: "safe-area", kind: "finding", title: "elements outside the safe area", status: "checked" },
  { id: "covered", kind: "finding", title: "elements under the shell's covered region", status: "checked" },
  { id: "focus-reach", kind: "finding", title: "an interactive element unreachable by pad from the default focus", status: "checked" },
  { id: "focus-trap", kind: "finding", title: "a focus trap: a control the pad cannot leave back to the default focus", status: "partial", note: "the pad graph is walked both ways, but og-ui's direction rule (nearest, wrapping) leaves no geometric trap (none in 600,000 random layouts); the real trap, a scope Back does not close, needs U3's layer stack" },
  { id: "layer-back", kind: "finding", title: "a layer without Back", status: "not checkable yet", note: "the layer stack and its input modes are U3's (§8.1); a frame has no layers yet" },
  { id: "feedback", kind: "finding", title: "an interactive element without hover or press states, or a style without a hover, focus or press sound", status: "partial", note: "og-ui's widgets carry their hover and press; a custom interactive container is checked for declared visual states (frame.motion), its resolved states arrive with U3's dump_ui" },
  { id: "motion", kind: "finding", title: "durations outside the style's bounds, missing reduced-motion fallbacks, input refused longer than the entrance", status: "not checkable yet", note: "the style's motion bounds and per-element fallbacks are U4's style v2 tokens on U2's states; the frame does not carry a transition's duration or its reduced variant yet" },
  { id: "art-slot", kind: "finding", title: "art slots still on their placeholder; focal points outside the crop", status: "not checkable yet", note: "slots are specified (og_ui::slot) but not built into a frame or drawn from the style yet (U1, U4); nothing lists a slot's art" },
  { id: "contrast", kind: "measure", title: "each live text's contrast on the drawn pixels, :1: its ink against the composited ground behind its line", status: "checked" },
  { id: "text-size", kind: "measure", title: "each text's size, CSS px (dense when its element is marked dense, og-ui's Props::dense)", status: "checked" },
  { id: "touch-target", kind: "measure", title: "each control's shorter side on a coarse pointer, CSS px", status: "checked", note: "an element's hitSlop is not in the frame; a link inside a rich text's sentence is marked inline" },
  { id: "text-scale", kind: "measure", title: "each text's size at the cell's text scale, as a percentage of its size at 100 %", status: "checked" },
  { id: "primary-actions", kind: "measure", title: "the buttons filled with the palette's primary, per layer", status: "not checkable yet", note: "the frame carries fills from og-ui-next's paint list, but does not yet carry the active palette's primary swatch" },
  { id: "elements", kind: "measure", title: "the frame's element count and draw commands", status: "checked" },
];

/** Pictures: their `text` is the picture's name, not words. */
export const PICTURES = new Set(["icon", "image"]);
