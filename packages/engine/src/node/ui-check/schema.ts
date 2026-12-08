// ── Seam 5 canonical UiFacts & checker schemas ─────────────────────────────

/** [x, y, width, height], CSS px. */
export type Rect4 = [number, number, number, number];

/** Authored text overflow policy on a retained UI text element. */
export type UiTextOverflowPolicy = "wrap" | "clip" | "ellipsis" | "fitShrink";

/** Retained UI host element tag (`crates/og-api/api/ui_wire.rs`). */
export type UiHostTag = "view" | "text" | "image" | "icon" | "scroll" | "input" | "line" | "effect" | "path" | "placeholder";

/** Scroll container geometry and offset facts in CSS pixels. */
export interface UiScrollFact {
  path: string;
  rect: Rect4;
  offsetX: number;
  offsetY: number;
  viewWidth: number;
  viewHeight: number;
  contentWidth: number;
  contentHeight: number;
}

/** Pure factual observation of one retained UI element (`crates/og-api/api/ui_facts.rs`). */
export interface UiElementFact {
  id: number;
  parent: number;
  path: string;
  tag: UiHostTag | string;
  layer: string;
  modal: boolean;
  modalDepth: number;
  role: string;
  name: string;
  agentId: string;
  rect: Rect4;
  bounds: Rect4;
  visible: Rect4;
  clip: Rect4 | null;
  clipped: boolean;
  scrollable: boolean;
  inFlow: boolean;
  allowOverlap: boolean;
  isVisual: boolean;
  isTouchControl: boolean;
  hasInteractiveFeedback: boolean;
  hasTooltip: boolean;
  disabled: boolean;
  focusable: boolean;
  focused: boolean;
  states: string[];
  occludedBy: string | null;
  textOverflow: UiTextOverflowPolicy;
  textRaw: string;
}

/** Per-line laid-out text fact (`Leaf::laid()`). */
export interface UiTextLineFact {
  sourcePath: string;
  lineIndex: number;
  sourceText: string;
  laidText: string;
  truncated: boolean;
  overflowUnclipped: [number, number];
  brokenWords: string[];
  baseFontSize: number;
  drawnFontSize: number;
  bounds: Rect4;
  clip: Rect4;
  inkSrgb: [number, number, number, number];
  halo: [number, number, number, number, number] | null;
  contrastRatio: number | null;
}

/** Real per-frame retained UI statistics. */
export interface UiFrameStats {
  elements: number;
  opsApplied: number;
  laidOutNodes: number;
  layoutPasses: number;
  paintQuads: number;
  retabled: boolean;
  filterLayers: number;
  atlasPages: number;
  frameMs: number;
  layoutMs: number;
}

/** Per-element state and transition presence facts. */
export interface UiMotionFact {
  path: string;
  activeStates: string[];
  trackedStates: string[];
  hasEnter: boolean;
  hasExit: boolean;
  settling: boolean;
}

/** Unified Seam 5 pure-fact UI snapshot (`og probe ui_facts` / `og inspect ui`). */
export interface UiFacts {
  tick: number;
  viewport: {
    width: number;
    height: number;
    dpr: number;
    safeArea: [number, number, number, number];
    coarsePointer: boolean;
    highContrast: boolean;
    reducedMotion: boolean;
    covered: Rect4;
    breakpoint: string;
  };
  style: string;
  contrast: "standard" | "high" | string;
  sounds: Record<string, boolean>;
  primarySwatches: number[][];
  elements: UiElementFact[];
  textLines: UiTextLineFact[];
  overlaps: Array<{ path: string; other: string; rect: Rect4; inFlow: boolean }>;
  fills: Array<{ rect: Rect4; color: number[] }>;
  scrolls: UiScrollFact[];
  a11y: {
    navigation?: boolean;
    focused: string;
    focusOrder: string[];
    nodes: Array<{ path: string; role: string; states: string[]; rect: Rect4 }>;
  };
  motion: UiMotionFact[];
  stats: UiFrameStats;
  warnings: string[];
}

/** One element as `dump_ui` / `NativeUiFrame` lists it. */
export interface UiElementDump {
  id: string;
  parent: string;
  path?: string;
  kind?: string;
  disabled?: boolean;
  clipped?: boolean;
  text: string;
  role?: string;
  name?: string;
  states?: string[];
  opaque?: boolean;
  detail?: Record<string, unknown>;
  /** Typed fields when produced by v2 producers. */
  modal?: boolean;
  modalDepth?: number;
  isVisual?: boolean;
  isTouchControl?: boolean;
  hasInteractiveFeedback?: boolean;
  hasTooltip?: boolean;
  focusable?: boolean;
  textOverflow?: UiTextOverflowPolicy;
  x: number;
  y: number;
  width: number;
  height: number;
}

/** What `dump_ui` writes. */
export interface UiDump {
  tick: number;
  surface?: { width: number; height: number; dpr: number } | null;
  style?: string | null;
  elements: UiElementDump[];
}

/** Native wire reading of a laid-out UI frame (`crates/og-runtime/src/ui_frame.rs`). */
export interface UiFrameSnapshot {
  viewport: {
    width: number;
    height: number;
    dpr: number;
    safeArea: [number, number, number, number];
    coarsePointer: boolean;
    highContrast: boolean;
    reducedMotion: boolean;
    covered: Rect4;
    breakpoint: string;
  };
  style: string;
  contrast: "standard" | "high";
  sounds: Record<string, boolean>;
  primary: number[][];
  elements: UiElementDump[];
  overlaps: Array<{ path: string; other: string; rect: Rect4; inFlow: boolean }>;
  dense?: string[];
  sideways?: string[];
  scrolls?: Array<{ path: string; rect: Rect4; offsetY: number; viewHeight: number; contentHeight: number }>;
  stats: { elements: number; rebuilt: number; laidOut: number; keptCommands: number };
  draws: number;
  texts: Array<{
    text: string;
    size: number;
    bounds: Rect4;
    clip: Rect4;
    color: number[];
    source?: { path: string | null; clipped: boolean };
  }>;
  fills: Array<{ rect: Rect4; color: number[] }>;
  grounds?: number[][];
  dimInks?: number[][];
  a11y: {
    navigation?: boolean;
    focused: string;
    focusOrder: string[];
    nodes: Array<{ path: string; role: string; states: string[]; rect: Rect4 }>;
  };
  motion: Array<{ path: string; states: Array<[string, string]> }>;
  warnings: string[];
}

/** Where a frame was taken: the screen and the cell of the sheet. */
export interface UiCell {
  screen: string;
  breakpoint: string;
  locale: string;
  style: string;
  layout?: string;
  scale: number;
  highContrast: boolean;
  state?: string;
}

export interface UiFinding {
  rule: string;
  paths: string[];
  measured: string;
  prop: string;
  /** Repair guidance derived strictly outside the engine in `ui-check` v2. */
  fix: string;
  cells: string[];
  value?: number;
  unit?: string;
  at?: UiFindingAt[];
}

export interface UiFindingAt {
  cell: string;
  viewport: [number, number];
  rect: Rect4 | null;
  value?: number;
  frame?: string | null;
}

export interface UiMeasure {
  measure: string;
  paths: string[];
  value: number;
  unit: string;
  detail: string;
  prop: string;
  cell: string;
  rect: Rect4 | null;
}

// ── the rules ──────────────────────────────────────────────────────────────

export type RuleStatus = "checked" | "partial" | "not checkable yet";

export interface UiRule {
  id: string;
  kind: "finding" | "measure";
  title: string;
  status: RuleStatus;
  note?: string;
}

export const RULES: readonly UiRule[] = [
  { id: "overlap", kind: "finding", title: "overlap (§6.2), across breakpoints and locales", status: "checked" },
  { id: "text-cut", kind: "finding", title: "text clipped without ellipsis, or unclipped past its box", status: "checked" },
  { id: "text-truncated", kind: "finding", title: "text truncated with an ellipsis but without a tooltip", status: "checked" },
  { id: "offscreen", kind: "finding", title: "an interactive element laid out past the screen with nothing to scroll to it", status: "checked" },
  { id: "pseudo-overflow", kind: "finding", title: "overflow under the pseudo-locale (+40 % length, accents, brackets)", status: "checked" },
  { id: "safe-area", kind: "finding", title: "visual or focusable elements outside the safe area", status: "checked" },
  { id: "covered", kind: "finding", title: "visual or focusable elements under the shell's covered region", status: "checked" },
  { id: "focus-reach", kind: "finding", title: "an interactive element unreachable by pad in the active modal layer", status: "checked" },
  { id: "focus-trap", kind: "finding", title: "a focus trap: a control the pad cannot leave back to the default focus", status: "partial", note: "walks the geometric pad graph both ways" },
  { id: "feedback", kind: "finding", title: "an interactive element without hover/active visual feedback, or a style without hover/focus/press sounds", status: "checked" },
  { id: "contrast", kind: "measure", title: "each live text's WCAG contrast ratio (:1)", status: "checked" },
  { id: "text-size", kind: "measure", title: "each text's drawn size in CSS px", status: "checked" },
  { id: "touch-target", kind: "measure", title: "each interactive control's shorter side on a coarse pointer (CSS px)", status: "checked" },
  { id: "text-scale", kind: "measure", title: "each text's drawn size at the cell's text scale (% of 100 %)", status: "checked" },
  { id: "primary-actions", kind: "measure", title: "buttons filled with the active pack's primary/accent swatch per modal layer", status: "checked" },
  { id: "elements", kind: "measure", title: "the frame's element count and paint quads", status: "checked" },
  { id: "hud-coverage", kind: "measure", title: "share of viewport area covered by visual non-modal HUD elements (%)", status: "checked" },
  { id: "min-contrast", kind: "measure", title: "lowest measured WCAG text contrast ratio across the frame (:1)", status: "checked" },
];

/** Pictures: their `text` is the picture's name, not words. */
export const PICTURES = new Set(["icon", "image"]);
