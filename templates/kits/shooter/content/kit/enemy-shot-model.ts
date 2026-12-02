import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "plasma", input: { kind: "material", desc: { color: [1, 0.26, 0.18], roughness: 0.3 } } },
      {
        name: "bolt",
        input: {
          kind: "part",
          desc: {
            material: "plasma",
            geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.2, depth: 0.48 } },
          },
        },
      },
    ],
  },
});
