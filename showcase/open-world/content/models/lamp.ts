import { file } from "@origingame/engine/author";
import { LAMP_LUMINANCE } from "../../lib/lamp.ts";

// Wrought-iron coastal streetlamp with stone plinth, tapered post, bracket arm,
// faceted glass lantern housing and warm flame core.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone", input: { kind: "material", desc: { color: [0.32, 0.31, 0.29], roughness: 0.92, metalness: 0.05 } } },
      { name: "iron", input: { kind: "material", desc: { color: [0.06, 0.07, 0.08], roughness: 0.42, metalness: 0.78 } } },
      { name: "light", input: { kind: "material", desc: { color: [1.0, 0.88, 0.62], emissive: [1.0, 0.78, 0.5], emissiveIntensity: LAMP_LUMINANCE, roughness: 0.15 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "stone",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.16, radiusBottom: 0.22, height: 0.55, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 0.275, 0] } }],
          },
        },
      },
      {
        name: "pole",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.055, radiusBottom: 0.09, height: 3.55, radialSegments: 10 } },
            placements: [{ transform: { position: [0, 2.3, 0] } }],
          },
        },
      },
      {
        name: "collar",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.14, radiusBottom: 0.1, height: 0.16, radialSegments: 8 } },
            placements: [{ transform: { position: [0, 4.02, 0] } }],
          },
        },
      },
      {
        name: "head",
        input: {
          kind: "part",
          desc: {
            material: "light",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.18, radiusBottom: 0.13, height: 0.36, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 4.28, 0] } }],
          },
        },
      },
      {
        name: "cap",
        input: {
          kind: "part",
          desc: {
            material: "iron",
            geometry: { kind: "coneGeometry", desc: { radius: 0.26, height: 0.26, radialSegments: 6 } },
            placements: [{ transform: { position: [0, 4.58, 0] } }],
          },
        },
      },
    ],
  },
});
