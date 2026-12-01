import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone", input: { kind: "material", desc: { color: [0.68, 0.67, 0.63], roughness: 0.82 } } },
      { name: "ring", input: { kind: "material", desc: { color: [0.24, 0.56, 0.68], roughness: 0.45, metalness: 0.35 } } },
      { name: "dormant", input: { kind: "material", desc: { color: [0.22, 0.34, 0.42], emissive: [0.1, 0.26, 0.38], emissiveIntensity: 0.6, roughness: 0.35 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.72, radiusBottom: 0.96, height: 0.45, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.225, 0] } }],
          },
        },
      },
      {
        name: "obelisk",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.34, radiusBottom: 0.52, height: 1.55, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 1.15, 0] } }],
          },
        },
      },
      {
        name: "collar",
        input: {
          kind: "part",
          desc: {
            material: "ring",
            geometry: { kind: "torusGeometry", desc: { radius: 0.52, tube: 0.08, radialSegments: 8, tubularSegments: 16 } },
            placements: [{ transform: { position: [0, 1.92, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
      {
        name: "crystal",
        input: {
          kind: "part",
          desc: {
            material: "dormant",
            geometry: { kind: "octahedronGeometry", desc: { radius: 0.38, detail: 0 } },
            placements: [{ transform: { position: [0, 2.45, 0] } }],
          },
        },
      },
    ],
  },
});
