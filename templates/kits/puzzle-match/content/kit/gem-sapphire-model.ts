import { file } from "@origingame/engine/author";

// Cushion-cut beveled royal blue sapphire cube with stepped crown and silver-gold bezel.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "sapphire",
        input: {
          kind: "material",
          desc: {
            color: [0.12, 0.42, 0.96],
            emissive: [0.04, 0.16, 0.55],
            emissiveIntensity: 0.55,
            roughness: 0.14,
            metalness: 0.14,
            clearcoat: 1.0,
            clearcoatRoughness: 0.08,
          },
        },
      },
      {
        name: "sapphireTop",
        input: {
          kind: "material",
          desc: {
            color: [0.42, 0.72, 1.0],
            emissive: [0.12, 0.32, 0.75],
            emissiveIntensity: 0.45,
            roughness: 0.10,
            metalness: 0.20,
            clearcoat: 1.0,
          },
        },
      },
      {
        name: "bezel",
        input: {
          kind: "material",
          desc: {
            color: [0.80, 0.86, 0.96],
            roughness: 0.22,
            metalness: 0.85,
          },
        },
      },
      {
        name: "core",
        input: {
          kind: "part",
          desc: {
            material: "sapphire",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.46, depth: 0.62 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
      {
        name: "table",
        input: {
          kind: "part",
          desc: {
            material: "sapphireTop",
            geometry: { kind: "boxGeometry", desc: { width: 0.44, height: 0.14, depth: 0.44 } },
            placements: [{ transform: { position: [0, 0.28, 0] } }],
          },
        },
      },
      {
        name: "collar",
        input: {
          kind: "part",
          desc: {
            material: "bezel",
            geometry: { kind: "boxGeometry", desc: { width: 0.66, height: 0.07, depth: 0.66 } },
            placements: [{ transform: { position: [0, -0.02, 0] } }],
          },
        },
      },
    ],
  },
});
