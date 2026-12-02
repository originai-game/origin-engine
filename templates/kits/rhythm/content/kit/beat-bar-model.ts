import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "bar-glow",
        input: {
          kind: "material",
          desc: {
            color: [0.46, 0.58, 0.86],
            emissive: [0.28, 0.44, 0.82],
            emissiveIntensity: 1.15,
            roughness: 0.22,
          },
        },
      },
      {
        name: "bar",
        input: {
          kind: "part",
          desc: {
            material: "bar-glow",
            geometry: { kind: "boxGeometry", desc: { width: 7.24, height: 0.03, depth: 0.09 } },
            placements: [{ transform: { position: [0, 0.025, 0] } }],
          },
        },
      },
    ],
  },
});
