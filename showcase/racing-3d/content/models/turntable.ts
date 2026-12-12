import { file } from "@origingame/engine/author";

// The back wall runs across the camera's diagonal, behind the turntable.
const bays = [-8, -6, -4, -2, 0, 2, 4, 6, 8];
function panel(x: number, y: number, depth: number) {
  return { transform: {
    position: [0.6 * x + 0.8 * depth, y, 0.8 * x - 0.6 * depth] as [number, number, number],
    quaternion: [0, -Math.sqrt(0.2), 0, Math.sqrt(0.8)] as [number, number, number, number],
  } };
}

// Showroom steel turntable plinth with brushed deck and subtle amber LED rim.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "deck", input: { kind: "material", desc: { color: [0.1, 0.11, 0.13], roughness: 0.26, metalness: 0.72 } } },
      { name: "bevel", input: { kind: "material", desc: { color: [0.22, 0.24, 0.28], roughness: 0.32, metalness: 0.85 } } },
      { name: "led", input: { kind: "material", desc: { color: [1.0, 0.78, 0.4], emissive: [1.0, 0.72, 0.3], emissiveIntensity: 3.2, roughness: 0.2 } } },
      { name: "wall", input: { kind: "part", desc: { material: "deck", geometry: { kind: "boxGeometry", desc: { width: 2, height: 8, depth: 0.3 } }, placements: bays.map((x) => panel(x, 3, 5.5)) } } },
      { name: "ribs", input: { kind: "part", desc: { material: "bevel", geometry: { kind: "boxGeometry", desc: { width: 0.18, height: 8, depth: 0.4 } }, placements: bays.map((x) => panel(x, 3, 5.3)) } } },
      { name: "strips", input: { kind: "part", desc: { material: "led", geometry: { kind: "boxGeometry", desc: { width: 0.06, height: 2.4, depth: 0.05 } }, placements: [-8, -6, -4, 4, 6, 8].map((x) => panel(x, 1.8, 5.08)) } } },
      { name: "baseboard", input: { kind: "part", desc: { material: "led", geometry: { kind: "boxGeometry", desc: { width: 18, height: 0.05, depth: 0.1 } }, placements: [panel(0, 0.5, 5.08)] } } },
      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "bevel",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 3.55, radiusBottom: 3.85, height: 0.22, radialSegments: 48 } },
            placements: [{ transform: { position: [0, 0.11, 0] } }],
          },
        },
      },
      {
        name: "surface",
        input: {
          kind: "part",
          desc: {
            material: "deck",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 3.4, radiusBottom: 3.4, height: 0.06, radialSegments: 48 } },
            placements: [{ transform: { position: [0, 0.25, 0] } }],
          },
        },
      },
      {
        name: "ring",
        input: {
          kind: "part",
          desc: {
            material: "led",
            geometry: { kind: "torusGeometry", desc: { radius: 3.46, tube: 0.035, radialSegments: 8, tubularSegments: 48 } },
            placements: [{ transform: { position: [0, 0.24, 0], quaternion: [Math.SQRT1_2, 0, 0, Math.SQRT1_2] } }],
          },
        },
      },
    ],
  },
});
