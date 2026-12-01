import { file } from "@origingame/engine/author";

// Stylized crimson raider creep walking along the cobblestone lane.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "tunic-mat", input: { kind: "material", desc: { color: [0.88, 0.20, 0.22], roughness: 0.62 } } },
      { name: "armor-mat", input: { kind: "material", desc: { color: [0.28, 0.30, 0.35], roughness: 0.46 } } },
      { name: "gold-mat", input: { kind: "material", desc: { color: [0.96, 0.78, 0.26], roughness: 0.36 } } },

      {
        name: "torso",
        input: {
          kind: "part",
          desc: {
            material: "tunic-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.72, depth: 0.46 } },
            placements: [{ transform: { position: [0, 0.52, 0] } }],
          },
        },
      },
      {
        name: "boots",
        input: {
          kind: "part",
          desc: {
            material: "armor-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.54, height: 0.22, depth: 0.42 } },
            placements: [{ transform: { position: [0, 0.11, 0] } }],
          },
        },
      },
      {
        name: "helm",
        input: {
          kind: "part",
          desc: {
            material: "armor-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.28, widthSegments: 12, heightSegments: 10 } },
            placements: [{ transform: { position: [0, 1.06, 0] } }],
          },
        },
      },
      {
        name: "crest",
        input: {
          kind: "part",
          desc: {
            material: "gold-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.1, height: 0.22, depth: 0.44 } },
            placements: [{ transform: { position: [0, 1.32, 0] } }],
          },
        },
      },
      {
        name: "shield",
        input: {
          kind: "part",
          desc: {
            material: "gold-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.56, depth: 0.48 } },
            placements: [{ transform: { position: [0.36, 0.56, 0.08] } }],
          },
        },
      },
    ],
  },
});
