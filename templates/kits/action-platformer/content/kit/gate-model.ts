import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "iron", input: { kind: "material", desc: { color: [0.76, 0.38, 0.24], roughness: 0.55, metalness: 0.4 } } },
      {
        name: "bars",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "boxGeometry", desc: { width: 0.45, height: 2.2, depth: 3.2 } },
          },
        },
      },
    ],
  },
});
