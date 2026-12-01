import { file } from "@origingame/engine/author";

// Luminous gold tactical selection bracket around the active build pad.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "gold-ring-mat",
        input: {
          kind: "material",
          desc: { color: [1.0, 0.84, 0.22], emissive: [0.55, 0.42, 0.06], roughness: 0.3 },
        },
      },
      {
        name: "bars-ns",
        input: {
          kind: "part",
          desc: {
            material: "gold-ring-mat",
            geometry: { kind: "boxGeometry", desc: { width: 2.02, height: 0.12, depth: 0.14 } },
            placements: [
              { transform: { position: [0, 0.16, -0.94] } },
              { transform: { position: [0, 0.16, 0.94] } },
            ],
          },
        },
      },
      {
        name: "bars-ew",
        input: {
          kind: "part",
          desc: {
            material: "gold-ring-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 0.12, depth: 2.02 } },
            placements: [
              { transform: { position: [-0.94, 0.16, 0] } },
              { transform: { position: [0.94, 0.16, 0] } },
            ],
          },
        },
      },
    ],
  },
});
