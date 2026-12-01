import { file } from "@origingame/engine/author";

// Multi-tiered ivory & slate Citadel Keep defended by the player.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stone-mat", input: { kind: "material", desc: { color: [0.84, 0.85, 0.88], roughness: 0.7 } } },
      { name: "trim-mat", input: { kind: "material", desc: { color: [0.56, 0.60, 0.68], roughness: 0.68 } } },
      { name: "roof-mat", input: { kind: "material", desc: { color: [0.18, 0.44, 0.84], roughness: 0.52 } } },
      { name: "gold-mat", input: { kind: "material", desc: { color: [0.95, 0.76, 0.22], roughness: 0.32 } } },
      { name: "door-mat", input: { kind: "material", desc: { color: [0.34, 0.24, 0.16], roughness: 0.85 } } },

      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "trim-mat",
            geometry: { kind: "boxGeometry", desc: { width: 2.6, height: 0.35, depth: 3.1 } },
            placements: [{ transform: { position: [0, 0.175, 0] } }],
          },
        },
      },
      {
        name: "keep-body",
        input: {
          kind: "part",
          desc: {
            material: "stone-mat",
            geometry: { kind: "boxGeometry", desc: { width: 2.1, height: 1.8, depth: 2.5 } },
            placements: [{ transform: { position: [0.1, 1.25, 0] } }],
          },
        },
      },
      {
        name: "gatehouse-door",
        input: {
          kind: "part",
          desc: {
            material: "door-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.24, height: 1.15, depth: 0.95 } },
            placements: [{ transform: { position: [-0.95, 0.92, 0] } }],
          },
        },
      },
      {
        name: "corner-turrets",
        input: {
          kind: "part",
          desc: {
            material: "stone-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.34, radiusBottom: 0.38, height: 2.45, radialSegments: 10 } },
            placements: [
              { transform: { position: [-0.82, 1.55, -1.12] } },
              { transform: { position: [-0.82, 1.55, 1.12] } },
              { transform: { position: [0.98, 1.55, -1.12] } },
              { transform: { position: [0.98, 1.55, 1.12] } },
            ],
          },
        },
      },
      {
        name: "turret-caps",
        input: {
          kind: "part",
          desc: {
            material: "roof-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.03, radiusBottom: 0.44, height: 0.72, radialSegments: 10 } },
            placements: [
              { transform: { position: [-0.82, 3.12, -1.12] } },
              { transform: { position: [-0.82, 3.12, 1.12] } },
              { transform: { position: [0.98, 3.12, -1.12] } },
              { transform: { position: [0.98, 3.12, 1.12] } },
            ],
          },
        },
      },
      {
        name: "central-spire",
        input: {
          kind: "part",
          desc: {
            material: "roof-mat",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.05, radiusBottom: 0.85, height: 1.2, radialSegments: 4 } },
            placements: [{ transform: { position: [0.1, 2.75, 0] } }],
          },
        },
      },
      {
        name: "spire-finial",
        input: {
          kind: "part",
          desc: {
            material: "gold-mat",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.16, widthSegments: 12, heightSegments: 10 } },
            placements: [{ transform: { position: [0.1, 3.42, 0] } }],
          },
        },
      },
      {
        name: "royal-banner",
        input: {
          kind: "part",
          desc: {
            material: "roof-mat",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 0.85, depth: 0.56 } },
            placements: [{ transform: { position: [-1.02, 1.85, 0] } }],
          },
        },
      },
    ],
  },
});
