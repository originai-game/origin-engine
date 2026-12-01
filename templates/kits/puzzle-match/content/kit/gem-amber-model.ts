import { file } from "@origingame/engine/author";

// Crisp 8-face golden-amber octahedron with equatorial gold ring.
const OCTA_VERTS = [
  1, 0, 0,
  -1, 0, 0,
  0, 1, 0,
  0, -1, 0,
  0, 0, 1,
  0, 0, -1,
];
const OCTA_INDICES = [
  0, 2, 4,
  4, 2, 1,
  1, 2, 5,
  5, 2, 0,
  4, 3, 0,
  1, 3, 4,
  5, 3, 1,
  0, 3, 5,
];

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "amber",
        input: {
          kind: "material",
          desc: {
            color: [0.98, 0.68, 0.08],
            emissive: [0.55, 0.28, 0.02],
            emissiveIntensity: 0.55,
            roughness: 0.14,
            metalness: 0.18,
            clearcoat: 1.0,
            clearcoatRoughness: 0.08,
          },
        },
      },
      {
        name: "goldBand",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 0.88, 0.44],
            emissive: [0.65, 0.46, 0.10],
            emissiveIntensity: 0.4,
            roughness: 0.2,
            metalness: 0.85,
          },
        },
      },
      {
        name: "crystal",
        input: {
          kind: "part",
          desc: {
            material: "amber",
            geometry: {
              kind: "polyhedronGeometry",
              desc: { vertices: OCTA_VERTS, indices: OCTA_INDICES, radius: 0.43, detail: 0 },
            },
            placements: [{ transform: { position: [0, 0.02, 0] } }],
          },
        },
      },
      {
        name: "ring",
        input: {
          kind: "part",
          desc: {
            material: "goldBand",
            geometry: { kind: "torusGeometry", desc: { radius: 0.36, tube: 0.045, radialSegments: 8, tubularSegments: 16 } },
            placements: [{ transform: { position: [0, 0.02, 0], quaternion: [0.707107, 0, 0, 0.707107] } }],
          },
        },
      },
    ],
  },
});
