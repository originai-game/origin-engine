import { file } from "@origingame/engine/author";

const STRAIGHT_HALF = 10;
const INNER_R = 9.4;
const OUTER_R = 18.6;
const CURB_INNER_R = 9.25;
const CURB_OUTER_R = 18.75;
const WALL_INNER_R = 8.4;
const WALL_OUTER_R = 19.65;

const quatY = (angle: number): [number, number, number, number] => [0, Math.sin(angle * 0.5), 0, Math.cos(angle * 0.5)];

interface Placement {
  readonly transform: {
    readonly position: [number, number, number];
    readonly quaternion?: [number, number, number, number];
  };
}

// Build alternating red/white racing curb placements around both inner and outer perimeters.
const redCurbs: Placement[] = [];
const whiteCurbs: Placement[] = [];
let curbIdx = 0;
function pushCurb(x: number, z: number, yaw: number) {
  const p: Placement = { transform: { position: [x, 0.045, z], quaternion: quatY(yaw) } };
  if (curbIdx % 2 === 0) redCurbs.push(p);
  else whiteCurbs.push(p);
  curbIdx++;
}

// Straight curbs along West and East edges.
for (const sideX of [-OUTER_R - 0.15, -INNER_R + 0.15, INNER_R - 0.15, OUTER_R + 0.15]) {
  for (let i = 0; i < 10; i++) {
    const z = -STRAIGHT_HALF + 1 + i * 2;
    pushCurb(sideX, z, 0);
  }
}

// Curved curbs around North (z = -10) and South (z = +10) 180-degree bends.
function addArcCurbs(cz: number, r: number, startAngle: number, endAngle: number, count: number) {
  for (let i = 0; i < count; i++) {
    const a = startAngle + ((i + 0.5) / count) * (endAngle - startAngle);
    const x = Math.cos(a) * r;
    const z = cz + Math.sin(a) * r;
    // Tangent along circle in XZ: (-sin a, cos a), local +Z aligns with tangent -> yaw = atan2(-sin a, cos a) = -a
    pushCurb(x, z, -a);
  }
}
addArcCurbs(-STRAIGHT_HALF, CURB_OUTER_R, Math.PI, Math.PI * 2, 24);
addArcCurbs(-STRAIGHT_HALF, CURB_INNER_R, Math.PI, Math.PI * 2, 14);
addArcCurbs(STRAIGHT_HALF, CURB_OUTER_R, 0, Math.PI, 24);
addArcCurbs(STRAIGHT_HALF, CURB_INNER_R, 0, Math.PI, 14);

// Build segmented low-profile outer & inner safety barrier walls around the bends.
const outerArcWalls: Placement[] = [];
const innerArcWalls: Placement[] = [];
const ARC_SEGS = 12;
for (let i = 0; i < ARC_SEGS; i++) {
  const aN = Math.PI + ((i + 0.5) / ARC_SEGS) * Math.PI;
  outerArcWalls.push({
    transform: {
      position: [Math.cos(aN) * WALL_OUTER_R, 0.38, -STRAIGHT_HALF + Math.sin(aN) * WALL_OUTER_R],
      quaternion: quatY(-aN),
    },
  });
  innerArcWalls.push({
    transform: {
      position: [Math.cos(aN) * WALL_INNER_R, 0.38, -STRAIGHT_HALF + Math.sin(aN) * WALL_INNER_R],
      quaternion: quatY(-aN),
    },
  });
  const aS = ((i + 0.5) / ARC_SEGS) * Math.PI;
  outerArcWalls.push({
    transform: {
      position: [Math.cos(aS) * WALL_OUTER_R, 0.38, STRAIGHT_HALF + Math.sin(aS) * WALL_OUTER_R],
      quaternion: quatY(-aS),
    },
  });
  innerArcWalls.push({
    transform: {
      position: [Math.cos(aS) * WALL_INNER_R, 0.38, STRAIGHT_HALF + Math.sin(aS) * WALL_INNER_R],
      quaternion: quatY(-aS),
    },
  });
}

// Dashed center-line markings along the track centerline.
const dashMarks: Placement[] = [];
for (let i = 0; i < 6; i++) {
  const z = -8.5 + i * 3.4;
  if (Math.abs(z) > 1.8) dashMarks.push({ transform: { position: [-14, 0.02, z] } });
  dashMarks.push({ transform: { position: [14, 0.02, z] } });
}
for (let i = 0; i < 10; i++) {
  const aN = Math.PI + ((i + 0.5) / 10) * Math.PI;
  dashMarks.push({
    transform: {
      position: [Math.cos(aN) * 14, 0.02, -STRAIGHT_HALF + Math.sin(aN) * 14],
      quaternion: quatY(-aN),
    },
  });
  const aS = ((i + 0.5) / 10) * Math.PI;
  dashMarks.push({
    transform: {
      position: [Math.cos(aS) * 14, 0.02, STRAIGHT_HALF + Math.sin(aS) * 14],
      quaternion: quatY(-aS),
    },
  });
}

// Checkered start/finish tiles across the West straight at (-14, 0.022, 0).
const checkDark: Placement[] = [];
const checkLight: Placement[] = [];
for (let row = 0; row < 2; row++) {
  for (let col = 0; col < 10; col++) {
    const x = -18.2 + col * 0.92;
    const z = -0.46 + row * 0.92;
    const p: Placement = { transform: { position: [x, 0.022, z] } };
    if ((row + col) % 2 === 0) checkLight.push(p);
    else checkDark.push(p);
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
            geometry: { kind: "boxGeometry", desc: { width: 120, height: 0.4, depth: 130 } },
            placements: [{ transform: { position: [0, -0.22, 0] } }],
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
                curveSegments: 32,
                shapes: [
                  {
                    commands: [
                      { op: "moveTo", args: [OUTER_R, -STRAIGHT_HALF] },
                      { op: "lineTo", args: [OUTER_R, STRAIGHT_HALF] },
                      { op: "absarc", args: { center: [0, STRAIGHT_HALF], radius: OUTER_R, start: 0, end: Math.PI } },
                      { op: "lineTo", args: [-OUTER_R, -STRAIGHT_HALF] },
                      { op: "absarc", args: { center: [0, -STRAIGHT_HALF], radius: OUTER_R, start: Math.PI, end: Math.PI * 2 } },
                      { op: "closePath" },
                    ],
                    holes: [
                      [
                        { op: "moveTo", args: [INNER_R, -STRAIGHT_HALF] },
                        { op: "lineTo", args: [INNER_R, STRAIGHT_HALF] },
                        { op: "absarc", args: { center: [0, STRAIGHT_HALF], radius: INNER_R, start: 0, end: Math.PI } },
                        { op: "lineTo", args: [-INNER_R, -STRAIGHT_HALF] },
                        { op: "absarc", args: { center: [0, -STRAIGHT_HALF], radius: INNER_R, start: Math.PI, end: Math.PI * 2 } },
                        { op: "closePath" },
                      ],
                    ],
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
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.09, depth: 1.9 } },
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
            geometry: { kind: "boxGeometry", desc: { width: 0.42, height: 0.09, depth: 1.9 } },
            placements: whiteCurbs,
          },
        },
      },
      {
        name: "straight-walls",
        input: {
          kind: "part",
          desc: {
            material: "barrier",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 0.76, depth: 20.4 } },
            placements: [
              { transform: { position: [-WALL_OUTER_R, 0.38, 0] } },
              { transform: { position: [WALL_OUTER_R, 0.38, 0] } },
              { transform: { position: [-WALL_INNER_R, 0.38, 0] } },
              { transform: { position: [WALL_INNER_R, 0.38, 0] } },
            ],
          },
        },
      },
      {
        name: "straight-rails",
        input: {
          kind: "part",
          desc: {
            material: "barrier-rail",
            geometry: { kind: "boxGeometry", desc: { width: 0.52, height: 0.14, depth: 20.5 } },
            placements: [
              { transform: { position: [-WALL_OUTER_R, 0.76, 0] } },
              { transform: { position: [WALL_OUTER_R, 0.76, 0] } },
              { transform: { position: [-WALL_INNER_R, 0.76, 0] } },
              { transform: { position: [WALL_INNER_R, 0.76, 0] } },
            ],
          },
        },
      },
      {
        name: "outer-arc-walls",
        input: {
          kind: "part",
          desc: {
            material: "barrier",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 0.76, depth: 5.3 } },
            placements: outerArcWalls,
          },
        },
      },
      {
        name: "inner-arc-walls",
        input: {
          kind: "part",
          desc: {
            material: "barrier",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 0.76, depth: 2.35 } },
            placements: innerArcWalls,
          },
        },
      },
      {
        name: "center-dashes",
        input: {
          kind: "part",
          desc: {
            material: "curb-white",
            geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 0.02, depth: 1.5 } },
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
              { transform: { position: [-19.4, 2.6, 0] } },
              { transform: { position: [-8.6, 2.6, 0] } },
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
            placements: [{ transform: { position: [-14, 4.9, 0] } }],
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
              { transform: { position: [-14, 5.45, 0] } },
              { transform: { position: [-14, 4.35, 0] } },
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
              { transform: { position: [-16.0, 4.9, 0] } },
              { transform: { position: [-14.0, 4.9, 0] } },
              { transform: { position: [-12.0, 4.9, 0] } },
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
            placements: [
              { transform: { position: [0, 1.4, -29.2] } },
              { transform: { position: [0, 1.4, -18.8] } },
              { transform: { position: [8.6, 1.4, 0] } },
              { transform: { position: [19.4, 1.4, 0] } },
              { transform: { position: [0, 1.4, 18.8] } },
              { transform: { position: [0, 1.4, 29.2] } },
            ],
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
            placements: [
              { transform: { position: [0, 2.9, -29.2] } },
              { transform: { position: [0, 2.9, -18.8] } },
              { transform: { position: [8.6, 2.9, 0] } },
              { transform: { position: [19.4, 2.9, 0] } },
              { transform: { position: [0, 2.9, 18.8] } },
              { transform: { position: [0, 2.9, 29.2] } },
            ],
          },
        },
      },
      {
        name: "infield-pad",
        input: {
          kind: "part",
          desc: {
            material: "infield",
            geometry: { kind: "boxGeometry", desc: { width: 12.5, height: 0.16, depth: 22 } },
            placements: [{ transform: { position: [0, 0.04, 0] } }],
          },
        },
      },
      {
        name: "timing-tower-base",
        input: {
          kind: "part",
          desc: {
            material: "tower-wall",
            geometry: { kind: "boxGeometry", desc: { width: 4.8, height: 3.4, depth: 6.4 } },
            placements: [{ transform: { position: [0, 1.7, 0] } }],
          },
        },
      },
      {
        name: "timing-tower-top",
        input: {
          kind: "part",
          desc: {
            material: "gantry-banner",
            geometry: { kind: "boxGeometry", desc: { width: 5.4, height: 1.5, depth: 7.0 } },
            placements: [{ transform: { position: [0, 4.15, 0] } }],
          },
        },
      },
      {
        name: "timing-tower-trim",
        input: {
          kind: "part",
          desc: {
            material: "glow-cyan",
            geometry: { kind: "boxGeometry", desc: { width: 5.6, height: 0.22, depth: 7.2 } },
            placements: [{ transform: { position: [0, 4.95, 0] } }],
          },
        },
      },
    ],
  },
});
