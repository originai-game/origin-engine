import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "hazard", input: { kind: "material", desc: { color: [0.94, 0.34, 0.22], roughness: 0.5 } } },
      { name: "frame", input: { kind: "material", desc: { color: [0.95, 0.96, 0.98], roughness: 0.65 } } },
      {
        name: "crossbar",
        input: {
          kind: "part",
          desc: {
            material: "hazard",
            geometry: { kind: "boxGeometry", desc: { width: 2.0, height: 0.34, depth: 0.26 } },
            placements: [{ transform: { position: [0, 0.16, 0] } }],
          },
        },
      },
      {
        name: "posts",
        input: {
          kind: "part",
          desc: {
            material: "frame",
            geometry: { kind: "boxGeometry", desc: { width: 0.16, height: 0.68, depth: 0.34 } },
            placements: [
              { transform: { position: [-0.92, 0, 0] } },
              { transform: { position: [0.92, 0, 0] } },
            ],
          },
        },
      },
    ],
  },
});
