import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "pad", input: { kind: "material", desc: { color: [0.95, 0.72, 0.18], roughness: 0.45 } } },
      {
        name: "plate",
        input: {
          kind: "part",
          desc: {
            material: "pad",
            geometry: { kind: "boxGeometry", desc: { width: 1.2, height: 0.16, depth: 1.4 } },
          },
        },
      },
    ],
  },
});
