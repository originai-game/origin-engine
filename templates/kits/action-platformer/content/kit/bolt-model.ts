import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "plasma", input: { kind: "material", desc: { color: [1.0, 0.44, 0.18], emissive: [0.95, 0.36, 0.12], roughness: 0.2 } } },
      {
        name: "bolt",
        input: {
          kind: "part",
          desc: {
            material: "plasma",
            geometry: { kind: "boxGeometry", desc: { width: 0.3, height: 0.22, depth: 0.3 } },
          },
        },
      },
    ],
  },
});
