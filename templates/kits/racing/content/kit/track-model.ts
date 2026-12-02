import { file } from "@origingame/engine/author";

const TRACK_HALF_WIDTH = 4.6;
const CURB_HALF_WIDTH = 4.75;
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
    const nx = dz / len;
    const nz = -dx / len;
    out.push({ x: cur.x + nx * offset, z: cur.z + nz * offset });
  }
  return out;
}

interface SegPose {
  readonly x: number;
  readonly z: number;
  readonly yaw: number;
}

function resampleArcSegments(loop: readonly Pt[], targetLen: number): SegPose[] {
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
  const out: SegPose[] = [];
  for (let i = 0; i < count; i++) {
    const a = sampleAt(i * step);
    const b = sampleAt((i + 1) * step);
    const mx = (a.x + b.x) * 0.5;
    const mz = (a.z + b.z) * 0.5;
    const yaw = Math.atan2(b.x - a.x, b.z - a.z);
    out.push({ x: mx, z: mz, yaw });
  }
  return out;
}

interface Placement {
  readonly transform: {
    readonly position: [number, number, number];
    readonly quaternion?: [number, number, number, number];
  };
}

// Road polygon outer boundary & inner hole in 2D extrude coordinates (x, -z).
const outerRoad = sampleOffsetLoop(60, TRACK_HALF_WIDTH);
const innerRoad = sampleOffsetLoop(60, -TRACK_HALF_WIDTH);

const outerCmds: Array<{ op: "moveTo" | "lineTo"; args: [number, number] } | { op: "closePath" }> = [
  { op: "moveTo", args: [outerRoad[0]!.x, -outerRoad[0]!.z] },
  ...outerRoad.slice(1).map((p) => ({ op: "lineTo" as const, args: [p.x, -p.z] as [number, number] })),
  { op: "closePath" },
];
const innerCmds: Array<{ op: "moveTo" | "lineTo"; args: [number, number] } | { op: "closePath" }> = [
  { op: "moveTo", args: [innerRoad[0]!.x, -innerRoad[0]!.z] },
  ...innerRoad.slice(1).map((p) => ({ op: "lineTo" as const, args: [p.x, -p.z] as [number, number] })),
  { op: "closePath" },
];

// Alternating red/white racing curbs along both circuit perimeters.
const redCurbs: Placement[] = [];
const whiteCurbs: Placement[] = [];
let curbIdx = 0;
for (const side of [CURB_HALF_WIDTH, -CURB_HALF_WIDTH]) {
  const segs = resampleArcSegments(sampleOffsetLoop(90, side), 3.2);
  for (const s of segs) {
    const p: Placement = { transform: { position: [s.x, 0.045, s.z], quaternion: quatY(s.yaw) } };
    if (curbIdx % 2 === 0) redCurbs.push(p);
    else whiteCurbs.push(p);
    curbIdx++;
  }
}

// Outer & inner safety barrier walls + blue top rails.
const barrierWalls: Placement[] = [];
const barrierRails: Placement[] = [];
for (const side of [WALL_HALF_WIDTH, -WALL_HALF_WIDTH]) {
  const segs = resampleArcSegments(sampleOffsetLoop(90, side), 6.5);
  for (const s of segs) {
    barrierWalls.push({ transform: { position: [s.x, 0.38, s.z], quaternion: quatY(s.yaw) } });
    barrierRails.push({ transform: { position: [s.x, 0.76, s.z], quaternion: quatY(s.yaw) } });
  }
}

// Dashed center-line markings along the circuit.
const dashMarks: Placement[] = [];
for (const s of resampleArcSegments(sampleOffsetLoop(90, 0), 5.6)) {
  if (Math.abs(s.x + 24) < 2.0 && Math.abs(s.z) < 2.2) continue;
  dashMarks.push({ transform: { position: [s.x, 0.02, s.z], quaternion: quatY(s.yaw) } });
}

// Checkered start/finish tiles across the West straight at (-24, 0.022, 0).
const checkDark: Placement[] = [];
const checkLight: Placement[] = [];
for (let row = 0; row < 2; row++) {
  for (let col = 0; col < 10; col++) {
    const x = -28.2 + col * 0.92;
    const z = -0.46 + row * 0.92;
    const p: Placement = { transform: { position: [x, 0.022, z] } };
    if ((row + col) % 2 === 0) checkLight.push(p);
    else checkDark.push(p);
  }
}

// Sector checkpoint flanking pylons & beacons at cp-1, cp-2, cp-3.
const center150 = sampleOffsetLoop(150, 0);
const sectorPylons: Placement[] = [];
const sectorBeacons: Placement[] = [];
for (const ctrlIdx of [3, 7, 11]) {
  const i = ctrlIdx * 10;
  const prev = center150[(i - 1 + 150) % 150]!;
  const cur = center150[i]!;
  const next = center150[(i + 1) % 150]!;
  const dx = next.x - prev.x;
  const dz = next.z - prev.z;
  const len = Math.hypot(dx, dz) || 1;
  const nx = dz / len;
  const nz = -dx / len;
  for (const sign of [-1, 1]) {
    const px = cur.x + nx * sign * 5.4;
    const pz = cur.z + nz * sign * 5.4;
    sectorPylons.push({ transform: { position: [px, 1.4, pz] } });
    sectorBeacons.push({ transform: { position: [px, 2.9, pz] } });
  }
}

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "turf", input: { kind: "material", desc: { color: [0.19, 0.46, 0.23], roughness: 0.92 } } },
      { name: "infield", input: { kind: "material", desc: { color: [0.22, 0.52, 0.26], roughness: 0.9 } } },
      { name: "asphalt", input: { kind: "material", desc: { color: [0.15, 0.17, 0.21], roughness: 0.78 } } },
      { name: "curb-red", input: { kind: "material", desc: { color: [0.88, 0.16, 0.16], roughness: 0.55 } } },
      { name: "curb-white", input: { kind: "material", desc: { color: [0.95, 0.96, 0.98], roughness: 0.52 } } },
      { name: "barrier", input: { kind: "material", desc: { color: [0.76, 0.80, 0.86], roughness: 0.48, metalness: 0.25 } } },
      { name: "barrier-rail", input: { kind: "material", desc: { color: [0.14, 0.52, 0.92], roughness: 0.4, metalness: 0.35 } } },
      { name: "gantry", input: { kind: "material", desc: { color: [0.20, 0.24, 0.30], roughness: 0.42, metalness: 0.55 } } },
      { name: "gantry-banner", input: { kind: "material", desc: { color: [0.09, 0.14, 0.22], roughness: 0.35, metalness: 0.3 } } },
      { name: "glow-green", input: { kind: "material", desc: { color: [0.18, 0.96, 0.45], emissive: [0.12, 0.9, 0.38], emissiveIntensity: 1.6, roughness: 0.2 } } },
      { name: "glow-amber", input: { kind: "material", desc: { color: [0.98, 0.74, 0.18], emissive: [0.95, 0.62, 0.1], emissiveIntensity: 1.4, roughness: 0.25 } } },
      { name: "glow-cyan", input: { kind: "material", desc: { color: [0.16, 0.85, 0.98], emissive: [0.1, 0.75, 0.95], emissiveIntensity: 1.4, roughness: 0.25 } } },
      { name: "check-black", input: { kind: "material", desc: { color: [0.07, 0.08, 0.10], roughness: 0.6 } } },
      { name: "tower-wall", input: { kind: "material", desc: { color: [0.84, 0.87, 0.91], roughness: 0.55 } } },
      {
        name: "ground",
        input: {
          kind: "part",
          desc: {
            material: "turf",
            geometry: { kind: "boxGeometry", desc: { width: 140, height: 0.4, depth: 160 } },
            placements: [{ transform: { position: [0, -0.22, 4] } }],
          },
        },
      },
      {
        name: "road-surface",
        input: {
          kind: "part",
          desc: {
            material: "asphalt",
            geometry: {
              kind: "extrudeGeometry",
              desc: {
                depth: 0.08,
                steps: 1,
                bevelEnabled: true,
                bevelThickness: 0.02,
                bevelSize: 0.05,
                bevelSegments: 2,
                curveSegments: 8,
                shapes: [
                  {
                    commands: outerCmds,
                    holes: [innerCmds],
                  },
                ],
              },
            },
            placements: [{ transform: { position: [0, -0.09, 0], quaternion: [-0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "curbs-red",
        input: {
          kind: "part",
          desc: {
            material: "curb-red",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.09, depth: 3.1 } },
            placements: redCurbs,
          },
        },
      },
      {
        name: "curbs-white",
        input: {
          kind: "part",
          desc: {
            material: "curb-white",
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.09, depth: 3.1 } },
            placements: whiteCurbs,
          },
        },
      },
      {
        name: "barrier-walls",
        input: {
          kind: "part",
          desc: {
            material: "barrier",
            geometry: { kind: "boxGeometry", desc: { width: 0.48, height: 0.76, depth: 7.0 } },
            placements: barrierWalls,
          },
        },
      },
      {
        name: "barrier-rails",
        input: {
          kind: "part",
          desc: {
            material: "barrier-rail",
            geometry: { kind: "boxGeometry", desc: { width: 0.54, height: 0.14, depth: 7.05 } },
            placements: barrierRails,
          },
        },
      },
      {
        name: "center-dashes",
        input: {
          kind: "part",
          desc: {
            material: "curb-white",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.02, depth: 1.6 } },
            placements: dashMarks,
          },
        },
      },
      {
        name: "check-tiles-light",
        input: {
          kind: "part",
          desc: {
            material: "curb-white",
            geometry: { kind: "boxGeometry", desc: { width: 0.9, height: 0.02, depth: 0.9 } },
            placements: checkLight,
          },
        },
      },
      {
        name: "check-tiles-dark",
        input: {
          kind: "part",
          desc: {
            material: "check-black",
            geometry: { kind: "boxGeometry", desc: { width: 0.9, height: 0.02, depth: 0.9 } },
            placements: checkDark,
          },
        },
      },
      {
        name: "gantry-pillars",
        input: {
          kind: "part",
          desc: {
            material: "gantry",
            geometry: { kind: "boxGeometry", desc: { width: 0.55, height: 5.2, depth: 0.65 } },
            placements: [
              { transform: { position: [-29.4, 2.6, 0] } },
              { transform: { position: [-18.6, 2.6, 0] } },
            ],
          },
        },
      },
      {
        name: "gantry-beam",
        input: {
          kind: "part",
          desc: {
            material: "gantry-banner",
            geometry: { kind: "boxGeometry", desc: { width: 11.4, height: 1.15, depth: 0.72 } },
            placements: [{ transform: { position: [-24, 4.9, 0] } }],
          },
        },
      },
      {
        name: "gantry-accent",
        input: {
          kind: "part",
          desc: {
            material: "glow-cyan",
            geometry: { kind: "boxGeometry", desc: { width: 11.0, height: 0.16, depth: 0.8 } },
            placements: [
              { transform: { position: [-24, 5.45, 0] } },
              { transform: { position: [-24, 4.35, 0] } },
            ],
          },
        },
      },
      {
        name: "start-lights",
        input: {
          kind: "part",
          desc: {
            material: "glow-green",
            geometry: { kind: "boxGeometry", desc: { width: 0.55, height: 0.45, depth: 0.84 } },
            placements: [
              { transform: { position: [-26.0, 4.9, 0] } },
              { transform: { position: [-24.0, 4.9, 0] } },
              { transform: { position: [-22.0, 4.9, 0] } },
            ],
          },
        },
      },
      {
        name: "sector-pylons",
        input: {
          kind: "part",
          desc: {
            material: "gantry",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 2.8, depth: 0.36 } },
            placements: sectorPylons,
          },
        },
      },
      {
        name: "sector-beacons",
        input: {
          kind: "part",
          desc: {
            material: "glow-amber",
            geometry: { kind: "boxGeometry", desc: { width: 0.46, height: 0.46, depth: 0.46 } },
            placements: sectorBeacons,
          },
        },
      },
      {
        name: "infield-pad",
        input: {
          kind: "part",
          desc: {
            material: "infield",
            geometry: { kind: "boxGeometry", desc: { width: 11.0, height: 0.16, depth: 18 } },
            placements: [{ transform: { position: [-2, 0.04, -5] } }],
          },
        },
      },
      {
        name: "timing-tower-base",
        input: {
          kind: "part",
          desc: {
            material: "tower-wall",
            geometry: { kind: "boxGeometry", desc: { width: 4.6, height: 3.4, depth: 6.0 } },
            placements: [{ transform: { position: [-2, 1.7, -5] } }],
          },
        },
      },
      {
        name: "timing-tower-top",
        input: {
          kind: "part",
          desc: {
            material: "gantry-banner",
            geometry: { kind: "boxGeometry", desc: { width: 5.2, height: 1.5, depth: 6.6 } },
            placements: [{ transform: { position: [-2, 4.15, -5] } }],
          },
        },
      },
      {
        name: "timing-tower-trim",
        input: {
          kind: "part",
          desc: {
            material: "glow-cyan",
            geometry: { kind: "boxGeometry", desc: { width: 5.4, height: 0.22, depth: 6.8 } },
            placements: [{ transform: { position: [-2, 4.95, -5] } }],
          },
        },
      },
    ],
  },
});
