import { file, ref } from "@origingame/engine/author";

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

function circuitPath(offset: number, y: number, count = 30): [number, number, number][] {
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
    // Outward normal (tz, -tx)
    pts.push([cur.x + (dz / len) * offset, y, cur.z + (-dx / len) * offset]);
  }
  return pts;
}

function yawAtCtrl(idx: number): number {
  const n = CIRCUIT_CTRL.length;
  const prev = CIRCUIT_CTRL[(idx - 1 + n) % n]!;
  const next = CIRCUIT_CTRL[(idx + 1) % n]!;
  return Math.atan2(next[0] - prev[0], next[1] - prev[1]);
}

export default file.scene({
  name: "Apex Chicane Circuit",
  resources: {
    "og.RenderSettings": {
      autoExposure: false,
      exposure: 1.0,
      bloom: true,
      bloomThreshold: 1.1,
      bloomIntensity: 0.2,
    },
  },
  paths: {
    "center-line": {
      points: circuitPath(0, 0.48, 30),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-1": {
      points: circuitPath(-2.1, 0.48, 30),
      kind: "catmullRom",
      closed: true,
    },
    "rival-line-2": {
      points: circuitPath(2.2, 0.48, 30),
      kind: "catmullRom",
      closed: true,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [1.0, 0.97, 0.92], intensity: 0.62 },
      },
    },
    {
      name: "kit-player",
      prefab: ref("base/kit/player"),
      components: {
        "og.Transform": {
          position: [-24.4, 0.72, 5.6],
          quaternion: [0, 1, 0, 0],
        },
      },
    },
    {
      name: "rival-1",
      prefab: ref("base/kit/rival1"),
      components: {
        "og.Transform": {
          position: [-21.9, 0.48, 2.8],
          quaternion: [0, 1, 0, 0],
        },
      },
    },
    {
      name: "rival-2",
      prefab: ref("base/kit/rival2"),
      components: {
        "og.Transform": {
          position: [-26.2, 0.48, 8.4],
          quaternion: [0, 1, 0, 0],
        },
      },
    },
    {
      name: "cp-0",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [-24, 1.2, 0], quaternion: quatY(yawAtCtrl(0)) },
        "og.Collider": { shape: "box", size: [11.2, 3.0, 2.8], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-1",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [-4, 1.2, -33], quaternion: quatY(yawAtCtrl(3)) },
        "og.Collider": { shape: "box", size: [11.2, 3.0, 2.8], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-2",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [14, 1.2, 1], quaternion: quatY(yawAtCtrl(7)) },
        "og.Collider": { shape: "box", size: [11.2, 3.0, 2.8], sensor: true, layers: 8 },
      },
    },
    {
      name: "cp-3",
      prefab: ref("base/kit/checkpoint"),
      components: {
        "og.Transform": { position: [8, 1.2, 40], quaternion: quatY(yawAtCtrl(11)) },
        "og.Collider": { shape: "box", size: [11.2, 3.0, 2.8], sensor: true, layers: 8 },
      },
    },
    {
      name: "boost-0",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [-24.4, 0.02, -7.0] },
      },
    },
    {
      name: "boost-1",
      prefab: ref("base/kit/boost-pad"),
      components: {
        "og.Transform": { position: [14.0, 0.02, 14.0], quaternion: quatY(yawAtCtrl(8)) },
      },
    },
  ],
});
