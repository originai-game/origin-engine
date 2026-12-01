import { file } from "@origingame/engine/author";

// Faceted hexagonal crimson ruby prism with pointed crown & pavilion.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "ruby",
        input: {
          kind: "material",
          desc: {
            color: [0.94, 0.12, 0.22],
            emissive: [0.45, 0.03, 0.07],
            emissiveIntensity: 0.55,
            roughness: 0.14,
            metalness: 0.12,
            clearcoat: 1.0,
            clearcoatRoughness: 0.08,
          },
        },
      },
      {
        name: "rubyFacet",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.38, 0.44],
            emissive: [0.65, 0.10, 0.14],
            emissiveIntensity: 0.45,
            roughness: 0.10,
            metalness: 0.15,
            clearcoat: 1.0,
          },
        },
      },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "ruby",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.33, radiusBottom: 0.33, height: 0.42, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
      {
        name: "crown",
        input: {
          kind: "part",
          desc: {
            material: "rubyFacet",
            geometry: { kind: "coneGeometry", desc: { radius: 0.33, height: 0.24, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.33, 0] } }],
          },
        },
      },
      {
        name: "pavilion",
        input: {
          kind: "part",
          desc: {
            material: "ruby",
            geometry: { kind: "coneGeometry", desc: { radius: 0.33, height: 0.20, radialSegments: 6 } },
            placements: [{ transform: { position: [0, -0.31, 0], quaternion: [1, 0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
