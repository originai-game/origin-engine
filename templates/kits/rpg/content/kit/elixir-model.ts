import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "gold", input: { kind: "material", desc: { color: [1.0, 0.78, 0.22], roughness: 0.25 } } },
      { name: "cork", input: { kind: "material", desc: { color: [0.68, 0.48, 0.28], roughness: 0.7 } } },
      {
        name: "flask",
        input: {
          kind: "part",
          desc: {
            material: "gold",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.42, depth: 0.36 } },
            placements: [{ transform: { position: [0, 0.21, 0] } }],
          },
        },
      },
      {
        name: "stopper",
        input: {
          kind: "part",
          desc: {
            material: "cork",
            geometry: { kind: "boxGeometry", desc: { width: 0.2, height: 0.16, depth: 0.2 } },
            placements: [{ transform: { position: [0, 0.48, 0] } }],
          },
        },
      },
    ],
  },
});
