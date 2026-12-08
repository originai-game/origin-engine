// Shared UI frame wire decoder and pure frame snapshot types (runtime + web + node).
import type { NativeUiFrame } from "../../types/internal.d.ts";
import type { Result } from "./result.ts";
import { decodeWire } from "./wire.ts";

/** [x, y, width, height], CSS px. */
export type Rect4 = [number, number, number, number];

/** Authored text overflow policy on a retained UI text element. */
export type UiTextOverflowPolicy = "wrap" | "clip" | "ellipsis" | "fitShrink";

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

export function readNativeUiFrame(bytes: Uint8Array): Result<UiFrameSnapshot> {
  const answer = decodeWire<Result<NativeUiFrame>>(bytes);
  if (!answer.ok) return answer;
  const f = answer.value;
  const rect = (v: readonly number[]): Rect4 => [v[0]!, v[1]!, v[2]!, v[3]!];
  return {
    ok: true,
    value: {
      ...f,
      viewport: { ...f.viewport, safeArea: rect(f.viewport.safeArea), covered: rect(f.viewport.covered) },
      primary: f.primary.map((color) => [...color]),
      elements: f.elements.map(({ detail, ...e }) => ({ ...detail, ...e, detail, states: [...e.states] })),
      overlaps: f.overlaps.map((o) => ({ ...o, rect: rect(o.rect) })),
      texts: f.texts.map(({ source, ...t }) => ({
        ...t, bounds: rect(t.bounds), clip: rect(t.clip), color: [...t.color],
        ...(source ? { source: { ...source, path: source.path ?? null } } : {}),
      })),
      fills: f.fills.map((fill) => ({ ...fill, rect: rect(fill.rect), color: [...fill.color] })),
      a11y: {
        ...f.a11y,
        focusOrder: [...f.a11y.focusOrder],
        nodes: f.a11y.nodes.map((node) => ({ ...node, states: [...node.states], rect: rect(node.rect) })),
      },
      motion: f.motion.map((m) => ({ ...m, states: m.states.map((s): [string, string] => [s[0]!, s[1]!]) })),
      warnings: [...f.warnings],
    },
  };
}
