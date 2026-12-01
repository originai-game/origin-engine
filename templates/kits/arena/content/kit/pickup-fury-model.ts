import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "pedestal", input: { kind: "material", desc: { color: [0.44, 0.36, 0.3], roughness: 0.68 } } },
      { name: "fury", input: { kind: "material", desc: { color: [0.98, 0.56, 0.14], roughness: 0.25, metalness: 0.3 } } },
      { name: "ring", input: { kind: "material", desc: { color: [0.96, 0.82, 0.26], roughness: 0.3, metalness: 0.6 } } },
      {
        name: "base",
        input: {
          kind: "part",
          desc: {
            material: "pedestal",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.32, radiusBottom: 0.4, height: 0.22 } },
            placements: [{ transform: { position: [0, -0.32, 0] } }],
          },
        },
      },
      {
        name: "core",
        input: {
          kind: "part",
          desc: {
            material: "fury",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.34 } },
            placements: [{ transform: { position: [0, 0.14, 0] } }],
          },
        },
      },
      {
        name: "crest",
        input: {
          kind: "part",
          desc: {
            material: "ring",
            geometry: { kind: "boxGeometry", desc: { width: 0.58, height: 0.12, depth: 0.58 } },
            placements: [{ transform: { position: [0, 0.14, 0], quaternion: [0, 0.382683, 0, 0.92388] } }],
          },
        },
      },
    ],
  },
});
