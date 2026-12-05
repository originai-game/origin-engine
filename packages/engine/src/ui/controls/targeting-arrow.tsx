import { Line, Show, Text, View, createMemo, type UiChild } from "@origingame/engine/ui";

export type TargetingArrowTone = "accent" | "danger" | "warn" | "success" | "gold" | "info";

export interface TargetingArrowProps {
  /** Start point `[x, y]` in container CSS px (e.g. dragged card origin). */
  from: readonly [number, number];
  /** End point `[x, y]` in container CSS px (e.g. pointer or locked enemy center). */
  to: readonly [number, number];
  /** Semantic color tone (default `"accent"`; use `"danger"` for hostile lock-on). */
  tone?: TargetingArrowTone | undefined;
  /** Target lock-on emphasis: thickens curve, lights arrowhead, and pulses the target reticle. Default false. */
  locked?: boolean | undefined;
  /** Upward curve arch factor, a fraction of the from–to distance (default `0.45`; `0` draws a straight line; any other value lifts at least 40 px). */
  arc?: number | undefined;
  /** Cubic-Bezier tessellation segments (default `24`, clamped `8..48`). */
  segments?: number | undefined;
  /** Arrowhead length in CSS px (default `15`, `18` when `locked`), at most 45% of the from–to distance. */
  headSize?: number | undefined;
  /** Draw a target ring around `to` (defaults to `true` when `locked`, else `false`). */
  reticle?: boolean | undefined;
  /** Toggle visibility cleanly without unmounting caller state (default `true`). Points under 4 px apart draw nothing either way. */
  active?: boolean | undefined;
  /** Optional floating target readout pill near the arrowhead (e.g. `"12 DMG"`, `"BURN"`); empty: none. */
  label?: string | undefined;
  /** Optional container classes, replacing the default `"absolute inset-0"` overlay; `from` and `to` are measured from its box. */
  class?: string | undefined;
}

const STROKE_MAIN: Record<TargetingArrowTone, string> = {
  accent: "stroke-accent",
  danger: "stroke-danger",
  warn: "stroke-warn",
  success: "stroke-success",
  gold: "stroke-gold",
  info: "stroke-info",
};

const STROKE_GLOW: Record<TargetingArrowTone, string> = {
  accent: "stroke-accent/30",
  danger: "stroke-danger/35",
  warn: "stroke-warn/30",
  success: "stroke-success/30",
  gold: "stroke-gold/30",
  info: "stroke-info/30",
};

const DOT_BG: Record<TargetingArrowTone, string> = {
  accent: "bg-accent",
  danger: "bg-danger",
  warn: "bg-warn",
  success: "bg-success",
  gold: "bg-gold",
  info: "bg-info",
};

const RING_TONE: Record<TargetingArrowTone, string> = {
  accent: "border-accent bg-accent/15 text-accent-ink",
  danger: "border-danger bg-danger-surface text-danger",
  warn: "border-warn bg-warn-surface text-warn",
  success: "border-success bg-success-surface text-success",
  gold: "border-gold bg-gold-surface text-gold",
  info: "border-info bg-info-surface text-info",
};

interface ArrowGeometry {
  shaft: number[];
  head: number[];
  valid: boolean;
}

function buildArrowGeometry(
  from: readonly [number, number],
  to: readonly [number, number],
  arc: number,
  segments: number,
  headSize: number,
): ArrowGeometry {
  const [x0, y0] = from;
  const [x3, y3] = to;
  const dx = x3 - x0;
  const dy = y3 - y0;
  const dist = Math.hypot(dx, dy);
  if (!Number.isFinite(dist) || dist < 4) {
    return { shaft: [], head: [], valid: false };
  }

  const lift = arc === 0 ? 0 : Math.max(40, dist * arc);
  const topY = Math.min(y0, y3);
  const p1x = x0 + dx * 0.14;
  const p1y = topY - lift * 0.85;
  const p2x = x0 + dx * 0.66;
  const p2y = topY - lift * 0.55;

  // Tangent at t = 1 is proportional to P3 - P2 (fallback to P3 - P0 when degenerate).
  let tx = x3 - p2x;
  let ty = y3 - p2y;
  let tLen = Math.hypot(tx, ty);
  if (tLen < 1e-3) {
    tx = dx;
    ty = dy;
    tLen = dist;
  }
  const ux = tx / tLen;
  const uy = ty / tLen;
  const px = -uy;
  const py = ux;

  const hs = Math.min(headSize, dist * 0.45);
  const halfWing = hs * 0.52;
  const notch = hs * 0.24;
  // Pull the shaft end back into the arrowhead base so the stroke never pokes through the point.
  const baseX = x3 - ux * (hs - notch);
  const baseY = y3 - uy * (hs - notch);

  const n = Math.min(48, Math.max(8, Math.round(segments)));
  const shaft: number[] = [];
  for (let i = 0; i <= n; i++) {
    const t = i / n;
    const mt = 1 - t;
    const mt2 = mt * mt;
    const t2 = t * t;
    const bx = mt2 * mt * x0 + 3 * mt2 * t * p1x + 3 * mt * t2 * p2x + t2 * t * baseX;
    const by = mt2 * mt * y0 + 3 * mt2 * t * p1y + 3 * mt * t2 * p2y + t2 * t * baseY;
    shaft.push(bx, by);
  }

  const leftX = x3 - ux * hs + px * halfWing;
  const leftY = y3 - uy * hs + py * halfWing;
  const rightX = x3 - ux * hs - px * halfWing;
  const rightY = y3 - uy * hs - py * halfWing;
  const head = [leftX, leftY, x3, y3, rightX, rightY, baseX, baseY];

  return { shaft, head, valid: true };
}

/**
 * Shows the player what they are aiming at while dragging a card or choosing a target: a curved arrow from `from` to `to`, with an optional reticle and readout.
 * Smooth cubic-Bezier targeting arrow tessellated via `<Line>` with a crisp
 * directional arrowhead, soft outer glow shaft, origin pip, and optional
 * lock-on target reticle + damage badge for card targeting and drag feedback.
 *
 * Also known as: aim arrow, target line, card targeting arrow, drag arrow, attack arrow, pointer arrow.
 */
export function TargetingArrow(props: TargetingArrowProps): UiChild {
  const tone = () => props.tone ?? "accent";
  const showReticle = () => props.reticle ?? props.locked === true;
  const geom = createMemo(() =>
    buildArrowGeometry(
      props.from,
      props.to,
      props.arc ?? 0.45,
      props.segments ?? 24,
      props.headSize ?? (props.locked ? 18 : 15),
    ),
  );

  return (
    <Show when={props.active !== false && geom().valid}>
      <View
        class={`pointer-events-none overflow-visible ${props.class ?? "absolute inset-0"}`}
        data-locked={props.locked === true || undefined}
      >
        <Line
          points={geom().shaft}
          class={`absolute inset-0 size-full pointer-events-none ${STROKE_GLOW[tone()]} ${props.locked ? "stroke-8" : "stroke-6"}`}
        />
        <Line
          points={geom().shaft}
          class={`absolute inset-0 size-full pointer-events-none ${STROKE_MAIN[tone()]} ${props.locked ? "stroke-4" : "stroke-3"}`}
        />
        <Line
          points={geom().head}
          closed
          class={`absolute inset-0 size-full pointer-events-none ${STROKE_MAIN[tone()]} ${props.locked ? "stroke-4" : "stroke-3"}`}
        />
        <View
          class={`absolute size-dot-lg -translate-x-1/2 -translate-y-1/2 rounded-capsule ${DOT_BG[tone()]} shadow-glow-sm`}
          style={{ left: `${props.from[0]}px`, top: `${props.from[1]}px` }}
        />
        <Show when={showReticle()}>
          <View
            class={`absolute size-lg -translate-x-1/2 -translate-y-1/2 rounded-capsule border-regular ${RING_TONE[tone()]} ${props.locked ? "animate-pulse" : ""}`}
            style={{ left: `${props.to[0]}px`, top: `${props.to[1]}px` }}
          />
        </Show>
        <Show when={props.label}>
          <View
            class={`absolute -translate-x-1/2 -translate-y-full -mt-3 px-sm py-xxs rounded-capsule bg-surface-raised inset-ring-hairline inset-ring-border-strong shadow-float`}
            style={{ left: `${props.to[0]}px`, top: `${props.to[1]}px` }}
          >
            <Text class="font-display text-base font-bold uppercase tabular-nums whitespace-nowrap text-fg">
              {props.label}
            </Text>
          </View>
        </Show>
      </View>
    </Show>
  );
}

/** The gallery mounts it inside a panel with a definite preview canvas size. */
export const ground = "panel";

export const fixtures: Record<string, Partial<TargetingArrowProps>> = {
  default: {
    from: [48, 176],
    to: [288, 56],
    tone: "accent",
    class: "relative w-pane-sm h-5xl rounded-block bg-well",
  },
  locked: {
    from: [56, 176],
    to: [304, 60],
    tone: "danger",
    locked: true,
    label: "14 DMG",
    class: "relative w-pane-sm h-5xl rounded-block bg-well",
  },
  buff: {
    from: [64, 168],
    to: [272, 68],
    tone: "gold",
    reticle: true,
    label: "+8 BLOCK",
    class: "relative w-pane-sm h-5xl rounded-block bg-well",
  },
};
