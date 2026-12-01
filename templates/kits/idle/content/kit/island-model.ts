import { file } from "@origingame/engine/author";

const PAD_POSITIONS: readonly (readonly [number, number])[] = [
  [0.0, -4.35],
  [2.8, -3.33],
  [4.28, -0.76],
  [3.77, 2.18],
  [1.49, 4.09],
  [-1.49, 4.09],
  [-3.77, 2.18],
  [-4.28, -0.76],
  [-2.8, -3.33],
];

function padPlacements(y: number) {
  return PAD_POSITIONS.map(([x, z]) => ({ transform: { position: [x, y, z] as [number, number, number] } }));
}

function spokePlacements() {
  return PAD_POSITIONS.map(([x, z]) => {
    const angle = Math.atan2(x, z);
    const half = angle * 0.5;
    return {
      transform: {
        position: [x * 0.5, 0.17, z * 0.5] as [number, number, number],
        quaternion: [0, Math.sin(half), 0, Math.cos(half)] as [number, number, number, number],
      },
    };
  });
}

function lanternPlacements(y: number) {
  const pts: { transform: { position: [number, number, number] } }[] = [];
  for (let i = 0; i < 9; i++) {
    const deg = i * 40 + 20;
    const rad = (deg * Math.PI) / 180;
    pts.push({ transform: { position: [Math.sin(rad) * 5.75, y, -Math.cos(rad) * 5.75] } });
  }
  return pts;
}

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "cliff", input: { kind: "material", desc: { color: [0.24, 0.27, 0.34], roughness: 0.92 } } },
      { name: "stone-rim", input: { kind: "material", desc: { color: [0.46, 0.49, 0.55], roughness: 0.78 } } },
      { name: "deck", input: { kind: "material", desc: { color: [0.30, 0.34, 0.42], roughness: 0.82 } } },
      { name: "brass", input: { kind: "material", desc: { color: [0.78, 0.58, 0.24], roughness: 0.34, metalness: 0.72 } } },
      { name: "pad-stone", input: { kind: "material", desc: { color: [0.38, 0.43, 0.52], roughness: 0.68 } } },
      { name: "conduit-glow", input: { kind: "material", desc: { color: [0.20, 0.84, 0.96], emissive: [0.16, 0.76, 0.95], emissiveIntensity: 1.4, roughness: 0.25 } } },
      { name: "amber-glow", input: { kind: "material", desc: { color: [1.0, 0.76, 0.24], emissive: [1.0, 0.68, 0.16], emissiveIntensity: 1.5, roughness: 0.2 } } },
      {
        name: "under-rock",
        input: {
          kind: "part",
          desc: {
            material: "cliff",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 6.2, radiusBottom: 3.1, height: 2.2, radialSegments: 9 } },
            placements: [{ transform: { position: [0, -1.2, 0] } }],
          },
        },
      },
      {
        name: "bevel-collar",
        input: {
          kind: "part",
          desc: {
            material: "stone-rim",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 6.45, radiusBottom: 6.2, height: 0.34, radialSegments: 18 } },
            placements: [{ transform: { position: [0, -0.05, 0] } }],
          },
        },
      },
      {
        name: "workshop-deck",
        input: {
          kind: "part",
          desc: {
            material: "deck",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 6.05, radiusBottom: 6.18, height: 0.16, radialSegments: 18 } },
            placements: [{ transform: { position: [0, 0.12, 0] } }],
          },
        },
      },
      {
        name: "central-dais",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 1.75, radiusBottom: 2.05, height: 0.26, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 0.26, 0] } }],
          },
        },
      },
      {
        name: "central-ring",
        input: {
          kind: "part",
          desc: {
            material: "amber-glow",
            geometry: { kind: "torusGeometry", desc: { radius: 1.92, tube: 0.055, radialSegments: 8, tubularSegments: 24 } },
            placements: [{ transform: { position: [0, 0.24, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "conduit-spokes",
        input: {
          kind: "part",
          desc: {
            material: "conduit-glow",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.05, depth: 3.1 } },
            placements: spokePlacements(),
          },
        },
      },
      {
        name: "foundation-pads",
        input: {
          kind: "part",
          desc: {
            material: "pad-stone",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.88, radiusBottom: 1.02, height: 0.14, radialSegments: 10 } },
            placements: padPlacements(0.21),
          },
        },
      },
      {
        name: "foundation-rings",
        input: {
          kind: "part",
          desc: {
            material: "conduit-glow",
            geometry: { kind: "torusGeometry", desc: { radius: 0.84, tube: 0.035, radialSegments: 6, tubularSegments: 16 } },
            placements: PAD_POSITIONS.map(([x, z]) => ({
              transform: { position: [x, 0.28, z] as [number, number, number], quaternion: [0.707107, 0, 0, 0.707107] as [number, number, number, number] },
            })),
          },
        },
      },
      {
        name: "rim-bollards",
        input: {
          kind: "part",
          desc: {
            material: "brass",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.14, radiusBottom: 0.18, height: 0.56, radialSegments: 8 } },
            placements: lanternPlacements(0.46),
          },
        },
      },
      {
        name: "rim-lanterns",
        input: {
          kind: "part",
          desc: {
            material: "amber-glow",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.15, widthSegments: 10, heightSegments: 8 } },
            placements: lanternPlacements(0.8),
          },
        },
      },
    ],
  },
});
