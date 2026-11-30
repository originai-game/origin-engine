import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "beacon", input: { kind: "material", desc: { color: [0.22, 0.88, 0.56], roughness: 0.35 } } },
      { name: "frame", input: { kind: "material", desc: { color: [0.85, 0.9, 0.95], roughness: 0.6 } } },
      {
        name: "portal",
        input: {
          kind: "part",
          desc: {
            material: "beacon",
            geometry: { kind: "boxGeometry", desc: { width: 0.9, height: 1.9, depth: 0.9 } },
          },
        },
      },
      {
        name: "lintel",
        input: {
          kind: "part",
          desc: {
            material: "frame",
            geometry: { kind: "boxGeometry", desc: { width: 1.2, height: 0.25, depth: 1.2 } },
            placements: [{ transform: { position: [0, 1.05, 0] } }],
          },
        },
      },
    ],
  },
});
