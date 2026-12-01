import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "bolt-mat", input: { kind: "material", desc: { color: [1.0, 0.86, 0.25], emissive: [0.45, 0.32, 0.04], roughness: 0.3 } } },
      {
        name: "shaft",
        input: {
          kind: "part",
          desc: {
            material: "bolt-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 0.12, depth: 0.62 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
