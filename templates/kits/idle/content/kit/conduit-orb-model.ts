import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "aether", input: { kind: "material", desc: { color: [0.58, 0.48, 1.0], emissive: [0.52, 0.34, 1.0], emissiveIntensity: 2.2, roughness: 0.12 } } },
      { name: "ring", input: { kind: "material", desc: { color: [0.32, 0.96, 1.0], emissive: [0.22, 0.90, 1.0], emissiveIntensity: 1.8, roughness: 0.16 } } },
      {
        name: "top-facet",
        input: {
          kind: "part",
          desc: {
            material: "aether",
            geometry: { kind: "coneGeometry", desc: { radius: 0.34, height: 0.48, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.24, 0] } }],
          },
        },
      },
      {
        name: "bottom-facet",
        input: {
          kind: "part",
          desc: {
            material: "aether",
            geometry: { kind: "coneGeometry", desc: { radius: 0.34, height: 0.48, radialSegments: 6 } },
            placements: [{ transform: { position: [0, -0.24, 0], quaternion: [1, 0, 0, 0] } }],
          },
        },
      },
      {
        name: "orbit-ring",
        input: {
          kind: "part",
          desc: {
            material: "ring",
            geometry: { kind: "torusGeometry", desc: { radius: 0.56, tube: 0.045, radialSegments: 6, tubularSegments: 18 } },
            placements: [{ transform: { quaternion: [0.382683, 0, 0, 0.92388] } }],
          },
        },
      },
    ],
  },
});
