import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "ice-mat", input: { kind: "material", desc: { color: [0.35, 0.94, 1.0], emissive: [0.16, 0.50, 0.62], roughness: 0.2 } } },
      {
        name: "shard",
        input: {
          kind: "part",
          desc: {
            material: "ice-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.2, widthSegments: 10, heightSegments: 8 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
