import { file } from "@origingame/engine/author";

const CELL = 1.18;
const tileDarkPlacements: { transform: { position: [number, number, number] } }[] = [];
const tileLightPlacements: { transform: { position: [number, number, number] } }[] = [];

for (let r = 0; r < 6; r++) {
  for (let c = 0; c < 6; c++) {
    const x = (c - 2.5) * CELL;
    const z = (r - 2.5) * CELL;
    const target = (r + c) % 2 === 0 ? tileLightPlacements : tileDarkPlacements;
    target.push({ transform: { position: [x, 0.0, z] } });
  }
}

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "obsidian", input: { kind: "material", desc: { color: [0.07, 0.085, 0.12], roughness: 0.65, metalness: 0.15 } } },
      { name: "stoneOuter", input: { kind: "material", desc: { color: [0.30, 0.32, 0.37], roughness: 0.78, metalness: 0.08 } } },
      { name: "stoneBevel", input: { kind: "material", desc: { color: [0.42, 0.43, 0.47], roughness: 0.68, metalness: 0.12 } } },
      { name: "tileDark", input: { kind: "material", desc: { color: [0.13, 0.16, 0.22], roughness: 0.48, metalness: 0.12 } } },
      { name: "tileLight", input: { kind: "material", desc: { color: [0.20, 0.24, 0.32], roughness: 0.44, metalness: 0.12 } } },
      { name: "goldTrim", input: { kind: "material", desc: { color: [0.86, 0.68, 0.26], roughness: 0.28, metalness: 0.85 } } },
      { name: "lanternGlow", input: { kind: "material", desc: { color: [1.0, 0.84, 0.46], emissive: [1.0, 0.72, 0.25], emissiveIntensity: 1.4, roughness: 0.2 } } },
      {
        name: "plinth",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "boxGeometry", desc: { width: 9.6, height: 0.65, depth: 9.6 } },
            placements: [{ transform: { position: [0, -0.58, 0] } }],
          },
        },
      },
      {
        name: "slab",
        input: {
          kind: "part",
          desc: {
            material: "stoneOuter",
            geometry: { kind: "boxGeometry", desc: { width: 8.85, height: 0.42, depth: 8.85 } },
            placements: [{ transform: { position: [0, -0.22, 0] } }],
          },
        },
      },
      {
        name: "socketBed",
        input: {
          kind: "part",
          desc: {
            material: "obsidian",
            geometry: { kind: "boxGeometry", desc: { width: 7.36, height: 0.12, depth: 7.36 } },
            placements: [{ transform: { position: [0, -0.06, 0] } }],
          },
        },
      },
      {
        name: "frameNS",
        input: {
          kind: "part",
          desc: {
            material: "stoneBevel",
            geometry: { kind: "boxGeometry", desc: { width: 8.6, height: 0.34, depth: 0.66 } },
            placements: [
              { transform: { position: [0, 0.10, -4.02] } },
              { transform: { position: [0, 0.10, 4.02] } },
            ],
          },
        },
      },
      {
        name: "frameWE",
        input: {
          kind: "part",
          desc: {
            material: "stoneBevel",
            geometry: { kind: "boxGeometry", desc: { width: 0.66, height: 0.34, depth: 7.4 } },
            placements: [
              { transform: { position: [-4.02, 0.10, 0] } },
              { transform: { position: [4.02, 0.10, 0] } },
            ],
          },
        },
      },
      {
        name: "inlayNS",
        input: {
          kind: "part",
          desc: {
            material: "goldTrim",
            geometry: { kind: "boxGeometry", desc: { width: 7.56, height: 0.08, depth: 0.12 } },
            placements: [
              { transform: { position: [0, 0.25, -3.70] } },
              { transform: { position: [0, 0.25, 3.70] } },
            ],
          },
        },
      },
      {
        name: "inlayWE",
        input: {
          kind: "part",
          desc: {
            material: "goldTrim",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 0.08, depth: 7.56 } },
            placements: [
              { transform: { position: [-3.70, 0.25, 0] } },
              { transform: { position: [3.70, 0.25, 0] } },
            ],
          },
        },
      },
      {
        name: "cornerPosts",
        input: {
          kind: "part",
          desc: {
            material: "stoneOuter",
            geometry: { kind: "boxGeometry", desc: { width: 0.96, height: 0.54, depth: 0.96 } },
            placements: [
              { transform: { position: [-4.06, 0.18, -4.06] } },
              { transform: { position: [4.06, 0.18, -4.06] } },
              { transform: { position: [-4.06, 0.18, 4.06] } },
              { transform: { position: [4.06, 0.18, 4.06] } },
            ],
          },
        },
      },
      {
        name: "cornerCaps",
        input: {
          kind: "part",
          desc: {
            material: "goldTrim",
            geometry: { kind: "boxGeometry", desc: { width: 0.68, height: 0.12, depth: 0.68 } },
            placements: [
              { transform: { position: [-4.06, 0.48, -4.06] } },
              { transform: { position: [4.06, 0.48, -4.06] } },
              { transform: { position: [-4.06, 0.48, 4.06] } },
              { transform: { position: [4.06, 0.48, 4.06] } },
            ],
          },
        },
      },
      {
        name: "cornerLanterns",
        input: {
          kind: "part",
          desc: {
            material: "lanternGlow",
            geometry: { kind: "coneGeometry", desc: { radius: 0.22, height: 0.34, radialSegments: 4 } },
            placements: [
              { transform: { position: [-4.06, 0.68, -4.06] } },
              { transform: { position: [4.06, 0.68, -4.06] } },
              { transform: { position: [-4.06, 0.68, 4.06] } },
              { transform: { position: [4.06, 0.68, 4.06] } },
            ],
          },
        },
      },
      {
        name: "tilesDark",
        input: {
          kind: "part",
          desc: {
            material: "tileDark",
            geometry: { kind: "boxGeometry", desc: { width: 1.08, height: 0.08, depth: 1.08 } },
            placements: tileDarkPlacements,
          },
        },
      },
      {
        name: "tilesLight",
        input: {
          kind: "part",
          desc: {
            material: "tileLight",
            geometry: { kind: "boxGeometry", desc: { width: 1.08, height: 0.08, depth: 1.08 } },
            placements: tileLightPlacements,
          },
        },
      },
    ],
  },
});
