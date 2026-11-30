import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "shell", input: { kind: "material", desc: { color: [0.88, 0.26, 0.3], roughness: 0.62 } } },
      { name: "crest", input: { kind: "material", desc: { color: [0.98, 0.62, 0.18], roughness: 0.45 } } },
      {
        name: "body",
        input: {
          kind: "part",
          desc: {
            material: "shell",
            geometry: { kind: "boxGeometry", desc: { width: 0.78, height: 0.85, depth: 0.78 } },
          },
        },
      },
      {
        name: "horn",
        input: {
          kind: "part",
          desc: {
            material: "crest",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.24, depth: 0.36 } },
            placements: [{ transform: { position: [0, 0.52, 0] } }],
          },
        },
      },
    ],
  },
});
