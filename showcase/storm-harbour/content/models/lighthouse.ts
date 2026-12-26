import { file } from "@origingame/engine/author";

// The light on the east headland: a tapered stone tower 24 m tall, its gallery,
// the lantern's glass and its dome. The lamp turns at 21.6 m (src/lighthouse.ts).
const PAINT = 0.72;
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "white", input: { kind: "material", desc: { color: [PAINT, PAINT, PAINT * 0.96], roughness: 0.6, grime: 0.6, grimeColor: [0.2, 0.17, 0.12], grimeHeight: 5 } } },
      { name: "red", input: { kind: "material", desc: { color: [0.42, 0.045, 0.03], roughness: 0.5, stains: 0.4 } } },
      { name: "iron", input: { kind: "material", desc: { color: [0.05, 0.055, 0.06], roughness: 0.45, metalness: 0.7 } } },
      { name: "glass", input: { kind: "material", desc: { color: [0.9, 0.95, 1], roughness: 0.03, opacity: 0.16 } } },
      { name: "burner", input: { kind: "material", desc: { color: [1, 0.9, 0.7], roughness: 0.4, emissive: [1, 0.86, 0.6], emissiveIntensity: 6 } } },
      { name: "window", input: { kind: "material", desc: { color: [0.02, 0.02, 0.02], roughness: 0.2, emissive: [1, 0.62, 0.28], emissiveIntensity: 0.004 } } },
      { name: "foot", input: { kind: "part", desc: { material: "white", geometry: { kind: "latheGeometry", desc: { segments: 48, points: [{ x: 5.2, y: -2 }, { x: 5.2, y: 0.5 }, { x: 4.6, y: 0.9 }, { x: 4.1, y: 1 }, { x: 3.75, y: 6.5 }] } } } } },
      { name: "band-low", input: { kind: "part", desc: { material: "red", geometry: { kind: "latheGeometry", desc: { segments: 48, points: [{ x: 3.75, y: 6.5 }, { x: 3.4, y: 11.5 }] } } } } },
      { name: "middle", input: { kind: "part", desc: { material: "white", geometry: { kind: "latheGeometry", desc: { segments: 48, points: [{ x: 3.4, y: 11.5 }, { x: 3.1, y: 16.2 }] } } } } },
      { name: "band-high", input: { kind: "part", desc: { material: "red", geometry: { kind: "latheGeometry", desc: { segments: 48, points: [{ x: 3.1, y: 16.2 }, { x: 2.85, y: 19.2 }, { x: 3.3, y: 19.6 }] } } } } },
      { name: "gallery", input: { kind: "part", desc: { material: "iron", geometry: { kind: "latheGeometry", desc: { segments: 48, points: [{ x: 2.6, y: 19.5 }, { x: 4.2, y: 19.7 }, { x: 4.2, y: 19.95 }, { x: 2.2, y: 19.95 }] } } } } },
      { name: "rail", input: { kind: "part", desc: { material: "iron", geometry: { kind: "torusGeometry", desc: { radius: 4.05, tube: 0.045, radialSegments: 8, tubularSegments: 64 } }, placements: [21.05, 20.5].map((y) => ({ transform: { position: [0, y, 0], quaternion: [0.70710678, 0, 0, 0.70710678] } })) } } },
      { name: "posts", input: { kind: "part", desc: { material: "iron", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.035, radiusBottom: 0.035, height: 1.1, radialSegments: 6 } }, placements: Array.from({ length: 24 }, (_, i) => ({ transform: { position: [4.05 * Math.cos(i * Math.PI / 12), 20.5, 4.05 * Math.sin(i * Math.PI / 12)] } })) } } },
      { name: "sill", input: { kind: "part", desc: { material: "white", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 2, radiusBottom: 2, height: 0.7, radialSegments: 32 } }, placements: [{ transform: { position: [0, 20.3, 0] } }] } } },
      { name: "lens", input: { kind: "part", desc: { material: "burner", geometry: { kind: "sphereGeometry", desc: { radius: 0.75, widthSegments: 24, heightSegments: 16 } }, placements: [{ transform: { position: [0, 21.7, 0] } }] } } },
      { name: "lantern", input: { kind: "part", desc: { material: "glass", geometry: { kind: "cylinderGeometry", desc: { radiusTop: 1.9, radiusBottom: 1.9, height: 2.4, radialSegments: 16, openEnded: true } }, placements: [{ transform: { position: [0, 21.85, 0] } }] } } },
      { name: "bars", input: { kind: "part", desc: { material: "iron", geometry: { kind: "boxGeometry", desc: { width: 0.07, height: 2.4, depth: 0.07 } }, placements: Array.from({ length: 16 }, (_, i) => ({ transform: { position: [1.92 * Math.cos(i * Math.PI / 8), 21.85, 1.92 * Math.sin(i * Math.PI / 8)] } })) } } },
      { name: "dome", input: { kind: "part", desc: { material: "red", geometry: { kind: "latheGeometry", desc: { segments: 32, points: [{ x: 2.2, y: 23 }, { x: 2.1, y: 23.3 }, { x: 1.6, y: 24.1 }, { x: 0.7, y: 24.7 }, { x: 0.2, y: 24.85 }, { x: 0.2, y: 25.4 }, { x: 0, y: 25.6 }] } } } } },
      { name: "windows", input: { kind: "part", desc: { material: "window", geometry: { kind: "boxGeometry", desc: { width: 0.6, height: 1, depth: 0.3 } }, placements: [[4, 3.95], [9, 3.6], [14, 3.28]].map(([y, r]) => ({ transform: { position: [0, y!, r!] } })) } } },
    ],
  },
});
