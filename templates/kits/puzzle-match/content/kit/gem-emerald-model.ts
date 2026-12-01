import { file } from "@origingame/engine/author";

// Sharp 4-sided faceted emerald bipyramid diamond with glowing girdle.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "emerald",
        input: {
          kind: "material",
          desc: {
            color: [0.08, 0.78, 0.36],
            emissive: [0.02, 0.38, 0.14],
            emissiveIntensity: 0.55,
            roughness: 0.12,
            metalness: 0.14,
            clearcoat: 1.0,
            clearcoatRoughness: 0.06,
          },
        },
      },
      {
        name: "emeraldBright",
        input: {
          kind: "material",
          desc: {
            color: [0.36, 0.96, 0.58],
            emissive: [0.10, 0.55, 0.24],
            emissiveIntensity: 0.5,
            roughness: 0.10,
            metalness: 0.18,
            clearcoat: 1.0,
          },
        },
      },
      {
        name: "upper",
        input: {
          kind: "part",
          desc: {
            material: "emeraldBright",
            geometry: { kind: "coneGeometry", desc: { radius: 0.45, height: 0.44, radialSegments: 4 } },
            placements: [{ transform: { position: [0, 0.22, 0], quaternion: [0, 0.382683, 0, 0.92388] } }],
          },
        },
      },
      {
        name: "lower",
        input: {
          kind: "part",
          desc: {
            material: "emerald",
            geometry: { kind: "coneGeometry", desc: { radius: 0.45, height: 0.36, radialSegments: 4 } },
            placements: [{ transform: { position: [0, -0.18, 0], quaternion: [0.92388, 0, 0.382683, 0] } }],
          },
        },
      },
    ],
  },
});
