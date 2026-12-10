import { file } from "@origingame/engine/author";

// Procedural fortified Arctic command bunker with sloped concrete walls,
// reinforced roof deck, armored blast door frame, and beacon housing.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "concrete", input: { kind: "material", desc: { color: [0.32, 0.36, 0.41], roughness: 0.86, metalness: 0.08 } } },
      { name: "armorSteel", input: { kind: "material", desc: { color: [0.16, 0.2, 0.25], roughness: 0.42, metalness: 0.75 } } },
      { name: "amberGlow", input: { kind: "material", desc: { color: [0.35, 0.2, 0.06], emissive: [1.0, 0.55, 0.14], emissiveIntensity: 0.00009, roughness: 0.22 } } },
      { name: "cyanHud", input: { kind: "material", desc: { color: [0.18, 0.82, 0.96], emissive: [0.15, 0.78, 0.95], emissiveIntensity: 0.00006, roughness: 0.15 } } },
      {
        name: "mainHull",
        input: {
          kind: "part",
          desc: {
            material: "concrete",
            geometry: { kind: "boxGeometry", desc: { width: 10.0, height: 3.4, depth: 7.4 } },
            placements: [{ transform: { position: [0, 1.7, 0] } }],
          },
        },
      },
      {
        name: "roofDeck",
        input: {
          kind: "part",
          desc: {
            material: "armorSteel",
            geometry: { kind: "boxGeometry", desc: { width: 10.6, height: 0.45, depth: 8.0 } },
            placements: [{ transform: { position: [0, 3.62, 0] } }],
          },
        },
      },
      {
        name: "buttress",
        input: {
          kind: "part",
          desc: {
            material: "armorSteel",
            geometry: { kind: "boxGeometry", desc: { width: 0.8, height: 3.5, depth: 1.1 } },
            placements: [
              { transform: { position: [-4.8, 1.75, 3.8] } },
              { transform: { position: [4.8, 1.75, 3.8] } },
              { transform: { position: [-4.8, 1.75, -3.8] } },
              { transform: { position: [4.8, 1.75, -3.8] } },
            ],
          },
        },
      },
      {
        name: "visorWindow",
        input: {
          kind: "part",
          desc: {
            material: "amberGlow",
            geometry: { kind: "boxGeometry", desc: { width: 5.4, height: 0.95, depth: 0.18 } },
            placements: [{ transform: { position: [0, 2.25, 3.72] } }],
          },
        },
      },
      {
        name: "commsTower",
        input: {
          kind: "part",
          desc: {
            material: "armorSteel",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.12, radiusBottom: 0.34, height: 5.2, radialSegments: 12 } },
            placements: [{ transform: { position: [3.2, 6.2, -1.6] } }],
          },
        },
      },
      {
        name: "radarDish",
        input: {
          kind: "part",
          desc: {
            material: "concrete",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 1.35, radiusBottom: 0.25, height: 0.55, radialSegments: 16 } },
            placements: [{ transform: { position: [3.2, 8.75, -1.35], quaternion: [0.46, 0, 0, 0.89] } }],
          },
        },
      },
      {
        name: "beaconTip",
        input: {
          kind: "part",
          desc: {
            material: "cyanHud",
            geometry: { kind: "sphereGeometry", desc: { radius: 0.28, widthSegments: 12, heightSegments: 10 } },
            placements: [{ transform: { position: [3.2, 9.25, -1.6] } }],
          },
        },
      },
    ],
  },
});
