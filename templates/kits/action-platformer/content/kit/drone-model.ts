import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "hull", input: { kind: "material", desc: { color: [0.48, 0.26, 0.82], roughness: 0.42, metalness: 0.35 } } },
      { name: "core", input: { kind: "material", desc: { color: [1.0, 0.68, 0.18], emissive: [0.75, 0.42, 0.08], roughness: 0.25 } } },
      {
        name: "chassis",
        input: {
          kind: "part",
          desc: {
            material: "hull",
            geometry: { kind: "boxGeometry", desc: { width: 0.72, height: 0.44, depth: 0.62 } },
          },
        },
      },
      {
        name: "wings",
        input: {
          kind: "part",
          desc: {
            material: "hull",
            geometry: { kind: "boxGeometry", desc: { width: 1.08, height: 0.12, depth: 0.34 } },
            placements: [{ transform: { position: [0, 0.12, 0] } }],
          },
        },
      },
      {
        name: "eye",
        input: {
          kind: "part",
          desc: {
            material: "core",
            geometry: { kind: "boxGeometry", desc: { width: 0.28, height: 0.22, depth: 0.68 } },
            placements: [{ transform: { position: [0, -0.04, 0] } }],
          },
        },
      },
    ],
  },
});
