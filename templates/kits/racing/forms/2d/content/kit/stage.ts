import { file, ref } from "@origingame/engine/author";

// 3D (x, z) -> 2D (x, -z): West straight goes UP (+Y), turns sweep clockwise.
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

function circuitPath2D(offset: number, count = 30): [number, number, number][] {
  const n = CIRCUIT_CTRL.length;
  const raw: { x: number; z: number }[] = [];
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
  const pts: [number, number, number][] = [];
  for (let i = 0; i < count; i++) {
    const prev = raw[(i - 1 + count) % count]!;
    const cur = raw[i]!;
    const next = raw[(i + 1) % count]!;
    const dx = next.x - prev.x;
    const dz = next.z - prev.z;
    const len = Math.hypot(dx, dz) || 1;
    const x3 = cur.x + (dz / len) * offset;
    const z3 = cur.z + (-dx / len) * offset;
    pts.push([x3, -z3, 0]);
  }
  return pts;
}

function rot2DAtCtrl(idx: number): number {
  const n = CIRCUIT_CTRL.length;
  const prev = CIRCUIT_CTRL[(idx - 1 + n) % n]!;
  const next = CIRCUIT_CTRL[(idx + 1) % n]!;
  return Math.atan2(-(next[0] - prev[0]), -(next[1] - prev[1]));
}

export default file.scene({
  name: "Apex Chicane Circuit 2D",
  paths: {
    "center-line": {
      points: circuitPath2D(0, 30),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-1": {
      points: circuitPath2D(-2.1, 30),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-2": {
      points: circuitPath2D(2.2, 30),
      kind: "catmullRom",
      closed: true,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "kit-player",
      prefab: ref("base/kit/player"),
      components: {
        "og.Transform": { position: [-24.4, -5.6, 0] },
      },
    },
    {
      name: "rival-1",
      prefab: ref("base/kit/rival1"),
      components: {
        "og.Transform": { position: [-21.9, -2.8, 0] },
      },
    },
    {
      name: "rival-2",
      prefab: ref("base/kit/rival2"),
      components: {
        "og.Transform": { position: [-26.2, -8.4, 0] },
      },
    },
    {
      name: "cp-0",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [-24, 0, 0], quaternion: quatZ(rot2DAtCtrl(0)) },
        "og.Collider": { shape: "box", size: [11.2, 2.8, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-1",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [-4, 33, 0], quaternion: quatZ(rot2DAtCtrl(3)) },
        "og.Collider": { shape: "box", size: [11.2, 2.8, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-2",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [14, -1, 0], quaternion: quatZ(rot2DAtCtrl(7)) },
        "og.Collider": { shape: "box", size: [11.2, 2.8, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-3",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [8, -40, 0], quaternion: quatZ(rot2DAtCtrl(11)) },
        "og.Collider": { shape: "box", size: [11.2, 2.8, 1], sensor: true, layers: 8 },
      },
    },
    {
      name: "boost-0",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [-24.4, 7.0, -0.3] },
      },
    },
    {
      name: "boost-1",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [14.0, -14.0, -0.3], quaternion: quatZ(rot2DAtCtrl(8)) },
      },
    },
  ],
});
