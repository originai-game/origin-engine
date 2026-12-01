import { file } from "@origingame/engine/author";

// Glowing lantern core orb animated by live segment timelines.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "flame",
        input: {
          kind: "material",
          desc: { color: [1, 0.82, 0.46], emissive: [1, 0.72, 0.34], emissiveIntensity: 2.2, roughness: 0.2 },
        },
      },
      {
        name: "core",
        input: {
          kind: "part",
          desc: {
            material: "flame",
            placements: [{ transform: { position: [0, 0, 0] } }],
            geometry: { kind: "sphereGeometry", desc: { radius: 0.22 } },
          },
        },
      },
    ],
  },
});
