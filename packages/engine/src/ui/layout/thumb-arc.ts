// Where a thumb's buttons lie: the first in the corner, the rest in quarter
// rings round it, each ring filled from the bottom edge up.

/** The clear space round the cluster and between two buttons, CSS px. */
const EDGE = 12;
const GAP = 6;

export interface ThumbSpot {
  /** From the end edge and the bottom edge to the button's box, CSS px. */
  end: number;
  bottom: number;
  size: number;
}

/** The places of `count` buttons `size` wide; the first is a third wider. */
export function thumbArc(count: number, size: number): ThumbSpot[] {
  const first = Math.round((size * 4) / 3);
  const at = EDGE + first / 2;
  const pitch = size + GAP;
  const out: ThumbSpot[] = count > 0 ? [{ end: EDGE, bottom: EDGE, size: first }] : [];
  // The first ring holds three, clear of the corner one.
  let radius = Math.max(first / 2 + GAP + size / 2, pitch / (2 * Math.sin(Math.PI / 8)));
  while (out.length < count) {
    // The most whose neighbours stay a pitch apart over the quarter turn.
    const step = 2 * Math.asin(Math.min(1, pitch / (2 * radius)));
    const holds = Math.floor(Math.PI / 2 / step + 1e-6) + 1;
    const here = Math.min(holds, count - out.length);
    const turn = here === holds ? Math.PI / 2 / (holds - 1) : step;
    for (let i = 0; i < here; i++) {
      out.push({
        end: Math.round(at + radius * Math.cos(turn * i) - size / 2),
        bottom: Math.max(EDGE, Math.round(at + radius * Math.sin(turn * i) - size / 2)),
        size,
      });
    }
    radius += pitch;
  }
  return out;
}
