import { file } from "@origingame/engine/author";

// Celestial spirit katana equipped to the heroine's hand slot.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "hilt", input: { kind: "material", desc: { color: [0.14, 0.08, 0.18], roughness: 0.55 } } },
      { name: "gold", input: { kind: "material", desc: { color: [0.95, 0.78, 0.34], roughness: 0.25, metalness: 0.88 } } },
      { name: "blade", input: { kind: "material", desc: { color: [0.85, 0.94, 1.0], emissive: [0.55, 0.8, 1.0], emissiveIntensity: 2.2, roughness: 0.12, metalness: 0.75 } } },
      {
        name: "grip",
        input: {
          kind: "part",
          desc: {
            material: "hilt",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.022, radiusBottom: 0.024, height: 0.28, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.14, 0] } }],
          },
        },
      },
      {
        name: "tsuba",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.065, radiusBottom: 0.065, height: 0.018, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 0.29, 0] } }],
          },
        },
      },
      {
        name: "steel",
        input: {
          kind: "part",
          desc: {
            material: "blade",
            geometry: { kind: "boxGeometry", desc: { width: 0.036, height: 0.88, depth: 0.012 } },
            placements: [{ transform: { position: [0, 0.74, 0] } }],
          },
        },
      },
    ],
  },
});
