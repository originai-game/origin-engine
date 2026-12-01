import { file } from "@origingame/engine/author";

// Frost Obelisk: ivory marble plinth supporting a faceted luminous cyan crystal spire.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "marble-mat", input: { kind: "material", desc: { color: [0.86, 0.91, 0.96], roughness: 0.62 } } },
      { name: "trim-mat", input: { kind: "material", desc: { color: [0.46, 0.72, 0.90], roughness: 0.45 } } },
      {
        name: "crystal-mat",
        input: {
          kind: "material",
          desc: { color: [0.24, 0.88, 1.0], emissive: [0.08, 0.36, 0.48], roughness: 0.22 },
        },
      },

      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "marble-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.18, height: 0.52, depth: 1.18 } },
            placements: [{ transform: { position: [0, 0.26, 0] } }],
          },
        },
      },
      {
        name: "collar",
        input: {
          kind: "part",
          desc: {
            material: "trim-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.56, radiusBottom: 0.64, height: 0.24, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.64, 0] } }],
          },
        },
      },
      {
        name: "obelisk-core",
        input: {
          kind: "part",
          desc: {
            material: "crystal-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.14, radiusBottom: 0.42, height: 1.55, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 1.52, 0] } }],
          },
        },
      },
      {
        name: "orb-crown",
        input: {
          kind: "part",
          desc: {
            material: "crystal-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.24, widthSegments: 12, heightSegments: 10 } },
            placements: [{ transform: { position: [0, 2.52, 0] } }],
          },
        },
      },
    ],
  },
});
