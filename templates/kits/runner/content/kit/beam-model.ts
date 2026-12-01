import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "hazard", input: { kind: "material", desc: { color: [0.96, 0.52, 0.14], roughness: 0.48 } } },
      { name: "pylon", input: { kind: "material", desc: { color: [0.92, 0.94, 0.97], roughness: 0.7 } } },
      {
        name: "beam",
        input: {
          kind: "part",
          desc: {
            material: "hazard",
            geometry: { kind: "boxGeometry", desc: { width: 8.6, height: 0.76, depth: 0.44 } },
            placements: [{ transform: { position: [0, 1.32, 0] } }],
          },
        },
      },
      {
        name: "pillars",
        input: {
          kind: "part",
          desc: {
            material: "pylon",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 2.1, depth: 0.5 } },
            placements: [
              { transform: { position: [-4.25, 1.05, 0] } },
              { transform: { position: [4.25, 1.05, 0] } },
            ],
          },
        },
      },
    ],
  },
});
