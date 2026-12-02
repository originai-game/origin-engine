import { file, ref } from "@origingame/engine/author";

const WALL_HALF_WIDTH = 5.5;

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

const quatY = (angle: number): [number, number, number, number] => [
  0,
  Math.sin(angle * 0.5),
  0,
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

function resampleArcSegments(loop: readonly Pt[], targetLen: number) {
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
  const out: Array<{ x: number; z: number; yaw: number; len: number }> = [];
  for (let i = 0; i < count; i++) {
    const a = sampleAt(i * step);
    const b = sampleAt((i + 1) * step);
    const dx = b.x - a.x;
    const dz = b.z - a.z;
    out.push({ x: (a.x + b.x) * 0.5, z: (a.z + b.z) * 0.5, yaw: Math.atan2(dx, dz), len: Math.hypot(dx, dz) });
  }
  return out;
}

const wallColliders: Array<{
  readonly name: string;
  readonly components: {
    readonly "og.Transform": {
      readonly position: [number, number, number];
      readonly quaternion?: [number, number, number, number];
    };
    readonly "og.Collider": {
      readonly shape: "box";
      readonly size: [number, number, number];
      readonly friction: number;
      readonly restitution: number;
      readonly layers: number;
    };
  };
}> = [
  {
    name: "ground-col",
    components: {
      "og.Transform": { position: [0, -0.2, 4] },
      "og.Collider": { shape: "box", size: [140, 0.4, 160], friction: 1.0, restitution: 0, layers: 1 },
    },
  },
];

for (const [tag, side] of [["out", WALL_HALF_WIDTH], ["in", -WALL_HALF_WIDTH]] as const) {
  const segs = resampleArcSegments(sampleOffsetLoop(90, side), 6.5);
  for (let i = 0; i < segs.length; i++) {
    const s = segs[i]!;
    wallColliders.push({
      name: `wall-${tag}-${i}`,
      components: {
        "og.Transform": {
          position: [s.x, 0.6, s.z],
          quaternion: quatY(s.yaw),
        },
        "og.Collider": {
          shape: "box",
          size: [0.65, 1.4, s.len + 0.65],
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
    model: ref("base/kit/track-model"),
    children: wallColliders,
  },
});
