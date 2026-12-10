import { file } from "@origingame/engine/author";

// Traditional Japanese Toro stone garden lantern with glowing firebox.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "granite", input: { kind: "material", desc: { color: [0.46, 0.45, 0.43], roughness: 0.92 } } },
      { name: "ember", input: { kind: "material", desc: { color: [1.0, 0.86, 0.54], emissive: [1.0, 0.72, 0.28], emissiveIntensity: 3.6, roughness: 0.2 } } },
      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "granite",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.34, radiusBottom: 0.44, height: 0.28, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.14, 0] } }],
          },
        },
      },
      {
        name: "pillar",
        input: {
          kind: "part",
          desc: {
            material: "granite",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.15, radiusBottom: 0.18, height: 0.95, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.75, 0] } }],
          },
        },
      },
      {
        name: "firebox",
        input: {
          kind: "part",
          desc: {
            material: "ember",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.22, radiusBottom: 0.22, height: 0.34, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 1.38, 0] } }],
          },
        },
      },
      {
        name: "roof",
        input: {
          kind: "part",
          desc: {
            material: "granite",
            geometry: { kind: "coneGeometry", desc: { radius: 0.54, height: 0.36, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 1.72, 0] } }],
          },
        },
      },
    ],
  },
});
