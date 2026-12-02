import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "deck-mat", input: { kind: "material", desc: { color: [0.46, 0.5, 0.56], roughness: 0.9 } } },
      { name: "trim-mat", input: { kind: "material", desc: { color: [0.3, 0.36, 0.44], roughness: 0.78 } } },
      { name: "breach-mat", input: { kind: "material", desc: { color: [0.88, 0.24, 0.22], roughness: 0.65 } } },
      {
        name: "deck",
        input: {
          kind: "part",
          desc: {
            material: "deck-mat",
            geometry: { kind: "boxGeometry", desc: { width: 22, height: 0.3, depth: 18 } },
            placements: [{ transform: { position: [0, -0.15, 0] } }],
          },
        },
      },
      {
        name: "walls",
        input: {
          kind: "part",
          desc: {
            material: "trim-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.4, height: 1.4, depth: 18 } },
            placements: [
              { transform: { position: [-10.8, 0.7, 0] } },
              { transform: { position: [10.8, 0.7, 0] } },
            ],
          },
        },
      },
      {
        name: "end-walls",
        input: {
          kind: "part",
          desc: {
            material: "trim-mat",
            geometry: { kind: "boxGeometry", desc: { width: 21.2, height: 1.4, depth: 0.4 } },
            placements: [
              { transform: { position: [0, 0.7, -8.8] } },
              { transform: { position: [0, 0.7, 8.8] } },
            ],
          },
        },
      },
      {
        name: "breach-line",
        input: {
          kind: "part",
          desc: {
            material: "breach-mat",
            geometry: { kind: "boxGeometry", desc: { width: 21, height: 0.04, depth: 0.16 } },
            placements: [{ transform: { position: [0, 0.02, 7.2] } }],
          },
        },
      },
    ],
  },
});
