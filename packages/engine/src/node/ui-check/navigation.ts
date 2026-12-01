import type { Rect4 } from "./schema.ts";

/** og-ui's own neighbour rule (crates/og-ui/src/nav.rs `neighbour`): the control a pad direction lands on, wrapping. */
export function neighbour(from: Rect4, cands: Array<[number, Rect4]>, dir: "up" | "down" | "left" | "right"): number | null {
  const fx = from[0] + from[2] / 2, fy = from[1] + from[3] / 2;
  const gap = (a0: number, a1: number, b0: number, b1: number) => Math.max(b0 - a1, a0 - b1, 0);
  const axes = (r: Rect4): [number, number] => {
    const cx = r[0] + r[2] / 2, cy = r[1] + r[3] / 2;
    if (dir === "down") return [cy - fy, gap(from[0], from[0] + from[2], r[0], r[0] + r[2])];
    if (dir === "up") return [fy - cy, gap(from[0], from[0] + from[2], r[0], r[0] + r[2])];
    if (dir === "right") return [cx - fx, gap(from[1], from[1] + from[3], r[1], r[1] + r[3])];
    return [fx - cx, gap(from[1], from[1] + from[3], r[1], r[1] + r[3])];
  };
  // That way: Android's FocusFinder, as og-ui's `toward`: past the focus at both edges, a control in the focus's beam (overlapping it across the
  // move) first (going up or down, unless the other is wholly nearer), then the least 13·major² + minor², `major`
  // edge to edge along the move, `minor` centre to centre across it.
  const horizontal = dir === "left" || dir === "right";
  type Toward = { beam: boolean; major: number; far: number; minor: number };
  const at = (r: Rect4): Toward | null => {
    const cx = r[0] + r[2] / 2, cy = r[1] + r[3] / 2;
    const [fr, fb, rr, rb] = [from[0] + from[2], from[1] + from[3], r[0] + r[2], r[1] + r[3]];
    // That way at both of its edges (FocusFinder's isCandidate): a row around the focus is no move out of it.
    const [thatWay, major, far] =
      dir === "down" ? [(from[1] < r[1] || fb <= r[1]) && fb < rb, r[1] - fb, rb - fb]
      : dir === "up" ? [(fb > rb || from[1] >= rb) && from[1] > r[1], from[1] - rb, from[1] - r[1]]
      : dir === "right" ? [(from[0] < r[0] || fr <= r[0]) && fr < rr, r[0] - fr, rr - fr]
      : [(fr > rr || from[0] >= rr) && from[0] > r[0], from[0] - rr, from[0] - r[0]];
    // A control inside the focus whose centre lies that way from the focus's (a row's own Remove button): the move
    // steps into it at no distance.
    const inside = r[0] >= from[0] - 0.5 && r[1] >= from[1] - 0.5 && rr <= fr + 0.5 && rb <= fb + 0.5
      && (dir === "down" ? cy > fy + 0.5 : dir === "up" ? cy < fy - 0.5 : dir === "right" ? cx > fx + 0.5 : cx < fx - 0.5);
    if (inside) return { beam: true, major: 0, far: 0, minor: horizontal ? Math.abs(cy - fy) : Math.abs(cx - fx) };
    if (!thatWay) return null;
    const overlap = (a0: number, a1: number, b0: number, b1: number) => Math.min(a1, b1) - Math.max(a0, b0) > 0.5;
    return {
      beam: horizontal ? overlap(from[1], fb, r[1], rb) : overlap(from[0], fr, r[0], rr),
      major: Math.max(0, major),
      far: Math.max(0, far),
      minor: horizontal ? Math.abs(cy - fy) : Math.abs(cx - fx),
    };
  };
  const weighted = (t: Toward) => 13 * t.major * t.major + t.minor * t.minor;
  const beats = (a: Toward, b: Toward): boolean => {
    if (a.beam !== b.beam) {
      const [inside, outside] = a.beam ? [a, b] : [b, a];
      if (horizontal || inside.major < outside.far) return a.beam;
    }
    return weighted(a) < weighted(b);
  };
  let near: [Toward, number] | null = null;
  for (const [k, r] of cands) {
    const t = at(r);
    if (t && (!near || beats(t, near[0]))) near = [t, k];
  }
  if (near) return near[1];
  let best: [number, number] | null = null;
  for (const [k, r] of cands) {
    const [along, across] = axes(r);
    if (along < -0.5) {
      const s = along + 3 * across;
      if (!best || s < best[0]) best = [s, k];
    }
  }
  return best ? best[1] : null;
}

/**
 * The focusable controls each pad direction leads to, from each: the graph pads walk. `views`, by control, its part
 * in view and the scroll it sits in: as og-ui's `step_focus`, a control in a scroll is scored by its part in view (the
 * focus as its candidates), and by its whole box only when it is wholly scrolled out.
 */
export function padGraph(rects: Rect4[], views?: Array<{ shown: Rect4 | null; scroller: string }>): number[][] {
  const seen = (k: number): Rect4 | null => {
    const v = views?.[k];
    return v && v.scroller && v.shown && v.shown[2] > 0.5 && v.shown[3] > 0.5 ? v.shown : null;
  };
  return rects.map((r0, i) => {
    const r = seen(i) ?? r0;
    const others = rects
      .map((o, j) => [j, seen(j) ?? o] as [number, Rect4])
      .filter(([j]) => j !== i);
    const out = new Set<number>();
    for (const d of ["up", "down", "left", "right"] as const) {
      const n = neighbour(r, others, d);
      if (n !== null) out.add(n);
    }
    return [...out];
  });
}

/**
 * Over a pad graph (each control's neighbours by direction) from the
 * default focus: the controls no path reaches, and those reached that no
 * path leads back from (a trap).
 */
export function padFindings(graph: number[][], start: number): Array<{ rule: "focus-reach" | "focus-trap"; index: number }> {
  const out: Array<{ rule: "focus-reach" | "focus-trap"; index: number }> = [];
  const seen = reachable(graph, start);
  for (let k = 0; k < graph.length; k++) {
    if (!seen.has(k)) out.push({ rule: "focus-reach", index: k });
    else if (!reachable(graph, k).has(start)) out.push({ rule: "focus-trap", index: k });
  }
  return out;
}

function reachable(graph: number[][], from: number): Set<number> {
  const seen = new Set([from]);
  const queue = [from];
  while (queue.length) for (const n of graph[queue.shift()!]!) if (!seen.has(n)) {
    seen.add(n);
    queue.push(n);
  }
  return seen;
}
