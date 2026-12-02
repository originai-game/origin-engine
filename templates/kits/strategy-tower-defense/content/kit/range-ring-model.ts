import { file } from "@origingame/engine/author";

// Translucent unit-radius ground range ring scaled dynamically to selected tower range.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      {
        name: "ring-edge-mat",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 1.0, 1.0],
            emissive: [0.45, 0.45, 0.45],
            roughness: 0.4,
            opacity: 0.72,
            doubleSided: true,
          },
        },
      },
      {
        name: "ring-fill-mat",
        input: {
          kind: "material",
          desc: {
            color: [1.0, 1.0, 1.0],
            emissive: [0.22, 0.22, 0.22],
            roughness: 0.6,
            opacity: 0.14,
            doubleSided: true,
          },
        },
      },
      {
        name: "outer-ring",
        input: {
          kind: "part",
          desc: {
            material: "ring-edge-mat",
            geometry: {
              kind: "ringGeometry",
              desc: { innerRadius: 0.96, outerRadius: 1.0, thetaSegments: 48 },
            },
            placements: [
              {
                transform: {
                  position: [0, 0.06, 0],
                  quaternion: [-0.7071068, 0, 0, 0.7071068],
                },
              },
            ],
          },
        },
      },
      {
        name: "inner-disc",
        input: {
          kind: "part",
          desc: {
            material: "ring-fill-mat",
            geometry: {
              kind: "circleGeometry",
              desc: { radius: 0.96, segments: 48 },
            },
            placements: [
              {
                transform: {
                  position: [0, 0.05, 0],
                  quaternion: [-0.7071068, 0, 0, 0.7071068],
                },
              },
            ],
          },
        },
      },
    ],
  },
});
