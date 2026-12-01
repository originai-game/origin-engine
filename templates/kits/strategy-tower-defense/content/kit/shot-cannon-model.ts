import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "shell-mat", input: { kind: "material", desc: { color: [1.0, 0.45, 0.14], emissive: [0.55, 0.20, 0.04], roughness: 0.35 } } },
      {
        name: "orb",
        input: {
          kind: "part",
          desc: {
            material: "shell-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.24, widthSegments: 12, heightSegments: 10 } },
            placements: [{ transform: { position: [0, 0, 0] } }],
          },
        },
      },
    ],
  },
});
