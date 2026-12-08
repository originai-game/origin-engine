// The native ABI's typed frame becomes the checker's document shape here.
// Open element inspection properties remain flattened in saved UI documents.
import type { NativeUiFrame } from "../../types/internal.d.ts";
import type { Result } from "../runtime/result.ts";
import { decodeWire } from "../runtime/wire.ts";
import type { Rect4, UiFrameSnapshot } from "./ui-check.ts";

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
