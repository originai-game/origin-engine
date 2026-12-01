import { file } from "@origingame/engine/author";

// Heavy Wave 3 Siege Guard juggernaut with broad dark-iron armor and crimson-gold trim.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "plate-mat", input: { kind: "material", desc: { color: [0.22, 0.22, 0.28], roughness: 0.40 } } },
      { name: "crimson-mat", input: { kind: "material", desc: { color: [0.85, 0.16, 0.20], roughness: 0.55 } } },
      { name: "gold-mat", input: { kind: "material", desc: { color: [0.98, 0.78, 0.22], roughness: 0.32 } } },

      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "plate-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.92, height: 1.02, depth: 0.72 } },
            placements: [{ transform: { position: [0, 0.62, 0] } }],
          },
        },
      },
      {
        name: "pauldrons",
        input: {
          kind: "part",
          desc: {
            material: "crimson-mat",
            geometry: { kind: "boxGeometry", desc: { width: 1.24, height: 0.34, depth: 0.56 } },
            placements: [{ transform: { position: [0, 1.02, 0] } }],
          },
        },
      },
      {
        name: "helm",
        input: {
          kind: "part",
          desc: {
            material: "plate-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.34, widthSegments: 12, heightSegments: 10 } },
            placements: [{ transform: { position: [0, 1.38, 0] } }],
          },
        },
      },
      {
        name: "crown",
        input: {
          kind: "part",
          desc: {
            material: "gold-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.72, height: 0.16, depth: 0.18 } },
            placements: [{ transform: { position: [0, 1.62, 0] } }],
          },
        },
      },
    ],
  },
});
