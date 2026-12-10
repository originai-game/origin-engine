import { file } from "@origingame/engine/author";

// Showroom steel turntable plinth with brushed deck and subtle amber LED rim.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "deck", input: { kind: "material", desc: { color: [0.1, 0.11, 0.13], roughness: 0.26, metalness: 0.72 } } },
      { name: "bevel", input: { kind: "material", desc: { color: [0.22, 0.24, 0.28], roughness: 0.32, metalness: 0.85 } } },
      { name: "led", input: { kind: "material", desc: { color: [1.0, 0.78, 0.4], emissive: [1.0, 0.72, 0.3], emissiveIntensity: 3.2, roughness: 0.2 } } },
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
