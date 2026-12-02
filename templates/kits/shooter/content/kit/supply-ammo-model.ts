import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "crate", input: { kind: "material", desc: { color: [0.95, 0.72, 0.16], roughness: 0.45, metalness: 0.3 } } },
      { name: "strap", input: { kind: "material", desc: { color: [0.22, 0.24, 0.28], roughness: 0.55 } } },
      {
        name: "box",
        input: {
          kind: "part",
          desc: {
            material: "crate",
            geometry: { kind: "boxGeometry", desc: { width: 0.6, height: 0.38, depth: 0.46 } },
          },
        },
      },
      {
        name: "band",
        input: {
          kind: "part",
          desc: {
            material: "strap",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.42, depth: 0.5 } },
          },
        },
      },
    ],
  },
});
