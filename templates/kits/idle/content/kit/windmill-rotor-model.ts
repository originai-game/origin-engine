import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "hub", input: { kind: "material", desc: { color: [0.85, 0.66, 0.28], roughness: 0.32, metalness: 0.7 } } },
      { name: "sail", input: { kind: "material", desc: { color: [0.76, 0.95, 1.0], emissive: [0.16, 0.62, 0.85], emissiveIntensity: 0.55, roughness: 0.38 } } },
      {
        name: "spinner",
        input: {
          kind: "part",
          desc: {
            material: "hub",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.16, widthSegments: 10, heightSegments: 8 } },
          },
        },
      },
      {
        name: "blades-v",
        input: {
          kind: "part",
          desc: {
            material: "sail",
            geometry: { kind: "boxGeometry", desc: { width: 0.22, height: 2.35, depth: 0.06 } },
          },
        },
      },
      {
        name: "blades-h",
        input: {
          kind: "part",
          desc: {
            material: "sail",
            geometry: { kind: "boxGeometry", desc: { width: 2.35, height: 0.22, depth: 0.06 } },
          },
        },
      },
    ],
  },
});
