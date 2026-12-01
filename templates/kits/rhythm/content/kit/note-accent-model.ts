import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "gold-rim", input: { kind: "material", desc: { color: [0.95, 0.72, 0.16], roughness: 0.22, metalness: 0.82 } } },
      { name: "radiant", input: { kind: "material", desc: { color: [1.0, 0.92, 0.42], emissive: [1.0, 0.82, 0.22], emissiveIntensity: 2.2, roughness: 0.12 } } },
      { name: "diamond", input: { kind: "material", desc: { color: [1.0, 1.0, 1.0], emissive: [1.0, 0.98, 0.88], emissiveIntensity: 2.4, roughness: 0.08 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "gold-rim",
            geometry: { kind: "boxGeometry", desc: { width: 1.42, height: 0.18, depth: 0.76 } },
            placements: [{ transform: { position: [0, 0.09, 0] } }],
          },
        },
      },
      {
        name: "halo",
        input: {
          kind: "part",
          desc: {
            material: "radiant",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.42, radiusBottom: 0.64, height: 0.32, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 0.32, 0] } }],
          },
        },
      },
      {
        name: "star-core",
        input: {
          kind: "part",
          desc: {
            material: "diamond",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.22 } },
            placements: [{ transform: { position: [0, 0.56, 0] } }],
          },
        },
      },
    ],
  },
});
