import { file } from "@origingame/engine/author";

// Faceted royal violet amethyst cylinder/cabochon with beveled crown rings.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "amethyst",
        input: {
          kind: "material",
          desc: {
            color: [0.68, 0.22, 0.94],
            emissive: [0.34, 0.08, 0.56],
            emissiveIntensity: 0.55,
            roughness: 0.14,
            metalness: 0.14,
            clearcoat: 1.0,
            clearcoatRoughness: 0.08,
          },
        },
      },
      {
        name: "lilacCap",
        input: {
          kind: "material",
          desc: {
            color: [0.86, 0.56, 1.0],
            emissive: [0.46, 0.18, 0.68],
            emissiveIntensity: 0.45,
            roughness: 0.10,
            metalness: 0.18,
            clearcoat: 1.0,
          },
        },
      },
      {
        name: "drum",
        input: {
          kind: "part",
          desc: {
            material: "amethyst",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.36, radiusBottom: 0.36, height: 0.36, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
      {
        name: "topBevel",
        input: {
          kind: "part",
          desc: {
            material: "lilacCap",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.24, radiusBottom: 0.36, height: 0.14, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 0.25, 0] } }],
          },
        },
      },
      {
        name: "bottomBevel",
        input: {
          kind: "part",
          desc: {
            material: "amethyst",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.36, radiusBottom: 0.24, height: 0.12, radialSegments: 12 } },
            placements: [{ transform: { position: [0, -0.24, 0] } }],
          },
        },
      },
    ],
  },
});
