import { file } from "@origingame/engine/author";

type XYZ = [number, number, number];

function panels(name: string, material: string, [width, height, depth]: XYZ, positions: XYZ[]) {
  return {
    name,
    input: {
      kind: "part" as const,
      desc: {
        material,
        geometry: { kind: "boxGeometry" as const, desc: { width, height, depth } },
        placements: positions.map(position => ({ transform: { position } })),
      },
    },
  };
}

// Dimensions relative to the bunker. Its front wall faces the apron at +Z.
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "concrete", input: { kind: "material", desc: { color: [0.32, 0.36, 0.41], roughness: 0.86, metalness: 0.08 } } },
      { name: "armorSteel", input: { kind: "material", desc: { color: [0.16, 0.2, 0.25], roughness: 0.42, metalness: 0.75 } } },
      { name: "amberGlow", input: { kind: "material", desc: { color: [0.35, 0.2, 0.06], emissive: [1.0, 0.55, 0.14], emissiveIntensity: 0.00009, roughness: 0.22 } } },
      { name: "cyanHud", input: { kind: "material", desc: { color: [0.18, 0.82, 0.96], emissive: [0.15, 0.78, 0.95], emissiveIntensity: 0.00006, roughness: 0.15 } } },
      { name: "snow", input: { kind: "material", desc: { color: [0.82, 0.88, 0.95], roughness: 0.86 } } },
      panels("shutters", "armorSteel", [1.3, 2.9, 0.4], [[-0.69, 1.45, 3.9], [0.69, 1.45, 3.9]]),
      panels("doorLights", "amberGlow", [0.08, 2.6, 0.08], [[-1.42, 1.35, 4], [1.42, 1.35, 4]]),
      panels("canopy", "armorSteel", [4.2, 0.2, 1.7], [[0, 3, 4.35]]),
      panels("bayMullions", "armorSteel", [0.14, 1.3, 0.23], [-4, -3.2, -2.4, -1.6, 1.6, 2.4, 3.2, 4].map(x => [x, 2.25, 3.86])),
      panels("sills", "armorSteel", [2.9, 0.16, 0.65], [[-2.9, 1.68, 3.9], [2.9, 1.68, 3.9]]),
      panels("roofSnow", "snow", [10.5, 0.14, 7.9], [[0, 3.9, 0]]),
      panels("controlRoom", "armorSteel", [4, 1.9, 3], [[-1.9, 4.88, 0]]),
      panels("controlRoof", "snow", [4.6, 0.17, 3.6], [[-1.9, 5.9, 0]]),
      panels("controlLights", "amberGlow", [0.62, 0.54, 0.08], [-3.4, -2.65, -1.9, -1.15, -0.4].map(x => [x, 5.18, 1.51])),
      panels("antennae", "armorSteel", [0.08, 3, 0.08], [[-3.6, 7, 0], [-2.9, 6.5, 0]]),
      panels("warning", "amberGlow", [0.15, 0.24, 0.15], [[-3.6, 8.5, 0], [-2.9, 8, 0]]),
      panels("railPosts", "armorSteel", [0.08, 0.9, 0.08], [-5, -3, -1, 1, 3, 5].map(x => [x, 4.4, 3.78])),
      panels("rail", "armorSteel", [10.2, 0.07, 0.08], [[0, 4.8, 3.78], [0, 4.4, 3.78]]),
      panels("generator", "concrete", [3.7, 3, 5], [[-7, 1.5, 0.5], [7, 1.5, 0.5]]),
      panels("generatorRoof", "snow", [4, 0.2, 5.3], [[-7, 3.1, 0.5], [7, 3.1, 0.5]]),
      panels("radarStand", "armorSteel", [3.45, 3.35, 1.05], [[-6.8, 1.68, 3.55]]),
      panels("radarHood", "snow", [3.55, 0.12, 1.45], [[-6.8, 3.45, 3.68]]),
      panels("radarSignals", "cyanHud", [0.18, 0.08, 0.08], [-8, -7.68, -7.36].map(x => [x, 0.65, 4.1])),
      panels("doorVents", "armorSteel", [0.95, 0.09, 0.12], [-0.69, 0.69].flatMap(x => [0.4, 0.6, 0.8, 1].map((y): XYZ => [x, y, 4.13]))),
      panels("doorLocks", "amberGlow", [0.45, 0.06, 0.1], [[-0.5, 1.6, 4.15], [0.5, 1.6, 4.15]]),
      panels("intakes", "armorSteel", [0.35, 1.6, 0.38], [5.6, 6.2, 6.8, 7.4, 8].map(x => [x, 2, 3.1])),
      panels("pipes", "armorSteel", [0.25, 0.25, 3], [5.6, 6.2, 6.8, 7.4].map(x => [x, 3.16, 3.5])),
      panels("coolantCage", "armorSteel", [0.16, 3, 0.16], [[5, 1.5, 7.3], [7.8, 1.5, 7.3], [7.8, 1.5, 4.5]]),
      panels("coolantLid", "armorSteel", [3.1, 0.26, 3.1], [[6.4, 2.95, 5.9], [6.4, 0.18, 5.9]]),
      panels("coolantStrip", "cyanHud", [2.8, 0.08, 0.06], [[6.4, 2.96, 7.46], [6.4, 0.2, 7.46]]),
      panels("apronRails", "armorSteel", [0.75, 0.7, 3.3], [-9.5, 9.5].flatMap(x => [6, 10, 14].map((z): XYZ => [x, 0.35, z]))),
      panels("apronLights", "amberGlow", [0.25, 0.09, 0.65], [-9.5, 9.5].flatMap(x => [6, 10, 14].map((z): XYZ => [x, 0.72, z]))),
      panels("seams", "armorSteel", [0.045, 0.01, 13.8], [-8, -4, 0, 4, 8].map(x => [x, 0.072, 10.5])),
      panels("joints", "armorSteel", [17.9, 0.01, 0.045], [5, 8, 11, 14, 17].map(z => [0, 0.073, z])),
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
            geometry: { kind: "boxGeometry", desc: { width: 2.6, height: 0.95, depth: 0.18 } },
            placements: [{ transform: { position: [-2.85, 2.25, 3.72] } }, { transform: { position: [2.85, 2.25, 3.72] } }],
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
