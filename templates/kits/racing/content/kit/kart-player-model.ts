import { file } from "@origingame/engine/author";

const WHEEL_Q: [number, number, number, number] = [0, 0, 0.707107, 0.707107];

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "paint", input: { kind: "material", desc: { color: [0.10, 0.70, 0.96], roughness: 0.28, metalness: 0.25, clearcoat: 0.85 } } },
      { name: "stripe", input: { kind: "material", desc: { color: [0.98, 0.78, 0.16], roughness: 0.3, metalness: 0.2 } } },
      { name: "carbon", input: { kind: "material", desc: { color: [0.13, 0.15, 0.19], roughness: 0.55, metalness: 0.35 } } },
      { name: "tyre", input: { kind: "material", desc: { color: [0.08, 0.09, 0.10], roughness: 0.85 } } },
      { name: "rim", input: { kind: "material", desc: { color: [0.85, 0.88, 0.92], roughness: 0.22, metalness: 0.85 } } },
      { name: "visor", input: { kind: "material", desc: { color: [0.12, 0.20, 0.32], roughness: 0.12, metalness: 0.65 } } },
      { name: "tail", input: { kind: "material", desc: { color: [1.0, 0.25, 0.18], emissive: [1.0, 0.22, 0.12], emissiveIntensity: 1.8, roughness: 0.2 } } },
      {
        name: "floor-pan",
        input: {
          kind: "part",
          desc: {
            material: "carbon",
            geometry: { kind: "boxGeometry", desc: { width: 1.38, height: 0.16, depth: 2.5 } },
            placements: [{ transform: { position: [0, -0.14, 0] } }],
          },
        },
      },
      {
        name: "chassis-main",
        input: {
          kind: "part",
          desc: {
            material: "paint",
            geometry: { kind: "boxGeometry", desc: { width: 1.06, height: 0.36, depth: 2.15 } },
            placements: [{ transform: { position: [0, 0.1, -0.08] } }],
          },
        },
      },
      {
        name: "nose-cone",
        input: {
          kind: "part",
          desc: {
            material: "paint",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 0.24, depth: 0.72 } },
            placements: [{ transform: { position: [0, 0.04, 1.15] } }],
          },
        },
      },
      {
        name: "front-wing",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "boxGeometry", desc: { width: 1.48, height: 0.1, depth: 0.32 } },
            placements: [{ transform: { position: [0, -0.06, 1.34] } }],
          },
        },
      },
      {
        name: "sidepods",
        input: {
          kind: "part",
          desc: {
            material: "paint",
            geometry: { kind: "boxGeometry", desc: { width: 0.28, height: 0.26, depth: 1.15 } },
            placements: [
              { transform: { position: [-0.62, 0.04, -0.05] } },
              { transform: { position: [0.62, 0.04, -0.05] } },
            ],
          },
        },
      },
      {
        name: "racing-stripe",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 0.04, depth: 2.35 } },
            placements: [{ transform: { position: [0, 0.29, 0.12] } }],
          },
        },
      },
      {
        name: "cockpit-seat",
        input: {
          kind: "part",
          desc: {
            material: "carbon",
            geometry: { kind: "boxGeometry", desc: { width: 0.62, height: 0.28, depth: 0.68 } },
            placements: [{ transform: { position: [0, 0.34, -0.18] } }],
          },
        },
      },
      {
        name: "helmet",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.24, widthSegments: 16, heightSegments: 12 } },
            placements: [{ transform: { position: [0, 0.64, -0.12] } }],
          },
        },
      },
      {
        name: "visor-band",
        input: {
          kind: "part",
          desc: {
            material: "visor",
            geometry: { kind: "boxGeometry", desc: { width: 0.36, height: 0.14, depth: 0.22 } },
            placements: [{ transform: { position: [0, 0.65, 0.04] } }],
          },
        },
      },
      {
        name: "wing-struts",
        input: {
          kind: "part",
          desc: {
            material: "carbon",
            geometry: { kind: "boxGeometry", desc: { width: 0.08, height: 0.42, depth: 0.22 } },
            placements: [
              { transform: { position: [-0.48, 0.44, -1.12] } },
              { transform: { position: [0.48, 0.44, -1.12] } },
            ],
          },
        },
      },
      {
        name: "rear-wing",
        input: {
          kind: "part",
          desc: {
            material: "stripe",
            geometry: { kind: "boxGeometry", desc: { width: 1.56, height: 0.1, depth: 0.38 } },
            placements: [{ transform: { position: [0, 0.66, -1.15] } }],
          },
        },
      },
      {
        name: "tail-bar",
        input: {
          kind: "part",
          desc: {
            material: "tail",
            geometry: { kind: "boxGeometry", desc: { width: 0.94, height: 0.1, depth: 0.08 } },
            placements: [{ transform: { position: [0, 0.18, -1.2] } }],
          },
        },
      },
      {
        name: "wheels",
        input: {
          kind: "part",
          desc: {
            material: "tyre",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.34, radiusBottom: 0.34, height: 0.28, radialSegments: 18 } },
            placements: [
              { transform: { position: [-0.78, -0.14, 0.88], quaternion: WHEEL_Q } },
              { transform: { position: [0.78, -0.14, 0.88], quaternion: WHEEL_Q } },
              { transform: { position: [-0.80, -0.14, -0.88], quaternion: WHEEL_Q } },
              { transform: { position: [0.80, -0.14, -0.88], quaternion: WHEEL_Q } },
            ],
          },
        },
      },
      {
        name: "hubs",
        input: {
          kind: "part",
          desc: {
            material: "rim",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.18, radiusBottom: 0.18, height: 0.31, radialSegments: 14 } },
            placements: [
              { transform: { position: [-0.78, -0.14, 0.88], quaternion: WHEEL_Q } },
              { transform: { position: [0.78, -0.14, 0.88], quaternion: WHEEL_Q } },
              { transform: { position: [-0.80, -0.14, -0.88], quaternion: WHEEL_Q } },
              { transform: { position: [0.80, -0.14, -0.88], quaternion: WHEEL_Q } },
            ],
          },
        },
      },
    ],
  },
});
