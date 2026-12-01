import { file } from "@origingame/engine/author";

// Siege Mortar: stout dark-iron & amber bastion with heavy brass barrel.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone-mat", input: { kind: "material", desc: { color: [0.46, 0.47, 0.52], roughness: 0.76 } } },
      { name: "iron-mat", input: { kind: "material", desc: { color: [0.24, 0.25, 0.29], roughness: 0.42 } } },
      { name: "amber-mat", input: { kind: "material", desc: { color: [0.94, 0.48, 0.16], roughness: 0.42 } } },
      { name: "brass-mat", input: { kind: "material", desc: { color: [0.88, 0.68, 0.24], roughness: 0.34 } } },

      {
        name: "bastion",
        input: {
          kind: "part",
          desc: {
            material: "stone-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.64, radiusBottom: 0.76, height: 0.86, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.43, 0] } }],
          },
        },
      },
      {
        name: "band",
        input: {
          kind: "part",
          desc: {
            material: "amber-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.69, radiusBottom: 0.69, height: 0.18, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.88, 0] } }],
          },
        },
      },
      {
        name: "carriage",
        input: {
          kind: "part",
          desc: {
            material: "iron-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.78, height: 0.42, depth: 0.78 } },
            placements: [{ transform: { position: [0, 1.15, 0] } }],
          },
        },
      },
      {
        name: "barrel",
        input: {
          kind: "part",
          desc: {
            material: "iron-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.26, radiusBottom: 0.34, height: 1.12, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 1.56, -0.28], quaternion: [-0.4226, 0, 0, 0.9063] } }],
          },
        },
      },
      {
        name: "muzzle-ring",
        input: {
          kind: "part",
          desc: {
            material: "brass-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.31, radiusBottom: 0.31, height: 0.16, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 1.88, -0.68], quaternion: [-0.4226, 0, 0, 0.9063] } }],
          },
        },
      },
    ],
  },
});
