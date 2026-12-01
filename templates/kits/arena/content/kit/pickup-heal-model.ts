import { file } from "@origingame/engine/author";

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "pedestal", input: { kind: "material", desc: { color: [0.76, 0.74, 0.68], roughness: 0.7 } } },
      { name: "emerald", input: { kind: "material", desc: { color: [0.2, 0.88, 0.52], roughness: 0.25, metalness: 0.2 } } },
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
        name: "orb",
        input: {
          kind: "part",
          desc: {
            material: "emerald",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.34 } },
            placements: [{ transform: { position: [0, 0.12, 0] } }],
          },
        },
      },
    ],
  },
});
