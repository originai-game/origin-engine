import { file } from "@origingame/engine/author";

const CURB_HALF_WIDTH = 4.75;
const WALL_HALF_WIDTH = 5.5;

// 3D (x, z) -> 2D (x, -z) so West straight runs UP (+Y) and turns sweep clockwise.
const CIRCUIT_CTRL: readonly (readonly [number, number])[] = [
  [-24.0, 0.0],
  [-24.0, -14.0],
  [-18.0, -27.0],
  [-4.0, -33.0],
  [12.0, -32.0],
  [24.0, -23.0],
  [24.0, -10.0],
  [14.0, 1.0],
  [14.0, 14.0],
  [23.0, 26.0],
  [20.0, 37.0],
  [8.0, 40.0],
  [-4.0, 35.0],
  [-14.0, 26.0],
  [-24.0, 14.0],
];

const quatZ = (angle: number): [number, number, number, number] => [
  0,
  0,
  Math.sin(angle * 0.5),
  Math.cos(angle * 0.5),
];

function cr(p0: number, p1: number, p2: number, p3: number, t: number): number {
  const t2 = t * t;
  const t3 = t2 * t;
  return 0.5 * (2 * p1 + (-p0 + p2) * t + (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 + (-p0 + 3 * p1 - 3 * p2 + p3) * t3);
}

interface Pt {
  readonly x: number;
  readonly z: number;
}

function sampleOffsetLoop(count: number, offset: number): Pt[] {
  const n = CIRCUIT_CTRL.length;
  const raw: Pt[] = [];
  for (let i = 0; i < count; i++) {
    const u = (i / count) * n;
    const seg = Math.floor(u) % n;
    const t = u - Math.floor(u);
    const p0 = CIRCUIT_CTRL[(seg - 1 + n) % n]!;
    const p1 = CIRCUIT_CTRL[seg]!;
    const p2 = CIRCUIT_CTRL[(seg + 1) % n]!;
    const p3 = CIRCUIT_CTRL[(seg + 2) % n]!;
    raw.push({ x: cr(p0[0], p1[0], p2[0], p3[0], t), z: cr(p0[1], p1[1], p2[1], p3[1], t) });
  }
  const out: Pt[] = [];
  for (let i = 0; i < count; i++) {
    const prev = raw[(i - 1 + count) % count]!;
    const cur = raw[i]!;
    const next = raw[(i + 1) % count]!;
    const dx = next.x - prev.x;
    const dz = next.z - prev.z;
    const len = Math.hypot(dx, dz) || 1;
    out.push({ x: cur.x + (dz / len) * offset, z: cur.z + (-dx / len) * offset });
  }
  return out;
}

function resampleArcSegments2D(loop: readonly Pt[], targetLen: number) {
  const n = loop.length;
  const cum: number[] = [0];
  let total = 0;
  for (let i = 0; i < n; i++) {
    const a = loop[i]!;
    const b = loop[(i + 1) % n]!;
    total += Math.hypot(b.x - a.x, b.z - a.z);
    cum.push(total);
  }
  const count = Math.max(8, Math.round(total / targetLen));
  const step = total / count;
  const sampleAt = (s: number): Pt => {
    const wrapped = ((s % total) + total) % total;
    let lo = 0;
    let hi = n - 1;
    while (lo < hi) {
      const mid = (lo + hi) >> 1;
      if (cum[mid + 1]! < wrapped) lo = mid + 1;
      else hi = mid;
    }
    const segLen = cum[lo + 1]! - cum[lo]! || 1;
    const f = (wrapped - cum[lo]!) / segLen;
    const a = loop[lo]!;
    const b = loop[(lo + 1) % n]!;
    return { x: a.x + (b.x - a.x) * f, z: a.z + (b.z - a.z) * f };
  };
  const out: Array<{ x: number; y: number; rotZ: number; len: number }> = [];
  for (let i = 0; i < count; i++) {
    const a = sampleAt(i * step);
    const b = sampleAt((i + 1) * step);
    const dx = b.x - a.x;
    const dy = -(b.z - a.z);
    // Local +Y aligns with (dx, dy) -> rotZ = atan2(-dx, dy)
    out.push({
      x: (a.x + b.x) * 0.5,
      y: -(a.z + b.z) * 0.5,
      rotZ: Math.atan2(-dx, dy),
      len: Math.hypot(dx, dy),
    });
  }
  return out;
}

interface ChildDef {
  readonly name: string;
  readonly components: Record<string, unknown>;
}

const children: ChildDef[] = [];

// Asphalt road ribbon segments around the full S-chicane & hairpin circuit.
const roadSegs = resampleArcSegments2D(sampleOffsetLoop(90, 0), 5.2);
for (let i = 0; i < roadSegs.length; i++) {
  const s = roadSegs[i]!;
  children.push({
    name: `road-${i}`,
    components: {
      "og.Transform": { position: [s.x, s.y, 0.5], quaternion: quatZ(s.rotZ) },
      "og.Sprite": { width: 9.4, height: s.len + 2.2, color: [0.15, 0.17, 0.21] },
    },
  });
}

// Dashed center-line markings.
const dashSegs = resampleArcSegments2D(sampleOffsetLoop(90, 0), 8.0);
for (let i = 0; i < dashSegs.length; i++) {
  const s = dashSegs[i]!;
  if (Math.abs(s.x + 24) < 2.0 && Math.abs(s.y) < 2.2) continue;
  children.push({
    name: `dash-${i}`,
    components: {
      "og.Transform": { position: [s.x, s.y, 0.65], quaternion: quatZ(s.rotZ) },
      "og.Sprite": { width: 0.24, height: 2.2, color: [0.92, 0.94, 0.96] },
    },
  });
}

// Alternating red & white curbs around both edges.
let curbIdx = 0;
for (const side of [CURB_HALF_WIDTH, -CURB_HALF_WIDTH]) {
  const segs = resampleArcSegments2D(sampleOffsetLoop(90, side), 4.8);
  for (const s of segs) {
    const red = curbIdx % 2 === 0;
    children.push({
      name: `curb-${curbIdx++}`,
      components: {
        "og.Transform": { position: [s.x, s.y, 0.7], quaternion: quatZ(s.rotZ) },
        "og.Sprite": {
          width: 0.48,
          height: s.len + 0.35,
          color: red ? [0.88, 0.16, 0.16] : [0.95, 0.96, 0.98],
        },
      },
    });
  }
}

// Checkered start/finish line across West straight (-24, 0).
for (let row = 0; row < 2; row++) {
  for (let col = 0; col < 10; col++) {
    const light = (row + col) % 2 === 0;
    children.push({
      name: `sf-${row}-${col}`,
      components: {
        "og.Transform": { position: [-28.2 + col * 0.92, -0.46 + row * 0.92, 0.85] },
        "og.Sprite": {
          width: 0.9,
          height: 0.9,
          color: light ? [0.96, 0.97, 0.98] : [0.08, 0.09, 0.11],
        },
      },
    });
  }
}

// Start/Finish overhead gantry posts, infield tower, and sector checkpoint stripes.
const rot2DAtCtrl = (idx: number) => {
  const n = CIRCUIT_CTRL.length;
  const prev = CIRCUIT_CTRL[(idx - 1 + n) % n]!;
  const next = CIRCUIT_CTRL[(idx + 1) % n]!;
  return Math.atan2(-(next[0] - prev[0]), -(next[1] - prev[1]));
};

children.push(
  {
    name: "gantry-left",
    components: {
      "og.Transform": { position: [-29.4, 0, 1.0] },
      "og.Sprite": { width: 0.7, height: 1.4, color: [0.16, 0.85, 0.98] },
    },
  },
  {
    name: "gantry-right",
    components: {
      "og.Transform": { position: [-18.6, 0, 1.0] },
      "og.Sprite": { width: 0.7, height: 1.4, color: [0.16, 0.85, 0.98] },
    },
  },
  {
    name: "infield-tower",
    components: {
      "og.Transform": { position: [-2, 5, 0.8] },
      "og.Sprite": { width: 5.2, height: 6.6, color: [0.12, 0.18, 0.28] },
    },
  },
  {
    name: "infield-tower-trim",
    components: {
      "og.Transform": { position: [-2, 5, 0.9] },
      "og.Sprite": { width: 4.2, height: 5.2, color: [0.16, 0.80, 0.95] },
    },
  },
  {
    name: "sector-1-stripe",
    components: {
      "og.Transform": { position: [-4, 33, 0.75], quaternion: quatZ(rot2DAtCtrl(3)) },
      "og.Sprite": { width: 9.2, height: 0.36, color: [0.98, 0.74, 0.18] },
    },
  },
  {
    name: "sector-2-stripe",
    components: {
      "og.Transform": { position: [14, -1, 0.75], quaternion: quatZ(rot2DAtCtrl(7)) },
      "og.Sprite": { width: 9.2, height: 0.36, color: [0.98, 0.74, 0.18] },
    },
  },
  {
    name: "sector-3-stripe",
    components: {
      "og.Transform": { position: [8, -40, 0.75], quaternion: quatZ(rot2DAtCtrl(11)) },
      "og.Sprite": { width: 9.2, height: 0.36, color: [0.98, 0.74, 0.18] },
    },
  },
);

// Static 2D outer & inner track barrier colliders (at z = 2 relative to backdrop z = -2 -> world z = 0).
for (const [tag, side] of [["out", WALL_HALF_WIDTH], ["in", -WALL_HALF_WIDTH]] as const) {
  const segs = resampleArcSegments2D(sampleOffsetLoop(90, side), 7.2);
  for (let i = 0; i < segs.length; i++) {
    const s = segs[i]!;
    children.push({
      name: `wall-${tag}-${i}`,
      components: {
        "og.Transform": { position: [s.x, s.y, 2], quaternion: quatZ(s.rotZ) },
        "og.Sprite": { width: 0.52, height: s.len + 0.65, color: [0.76, 0.80, 0.86] },
        "og.Collider": {
          shape: "box",
          size: [0.65, s.len + 0.65, 1],
          friction: 0.35,
          restitution: 0.12,
          layers: 1,
        },
      },
    });
  }
}

export default file.prefab({
  entity: {
    name: "kit-backdrop",
    components: {
      "og.Transform": { position: [0, 0, -2] },
      "og.Sprite": { width: 140, height: 180, color: [0.19, 0.46, 0.23] },
    },
    children,
  },
});
