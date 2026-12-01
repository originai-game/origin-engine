import { file } from "@origingame/engine/author";

const beatBarPositions: Array<{ transform: { position: [number, number, number] } }> = [];
for (let z = -26; z <= 0; z += 4) {
  beatBarPositions.push({ transform: { position: [0, 0.03, z] } });
}

const pylonZ = [-24, -17, -10, -3];
const leftPylons = pylonZ.map((z) => ({ transform: { position: [-5.6, 1.3, z] as [number, number, number] } }));
const rightPylons = pylonZ.map((z) => ({ transform: { position: [5.6, 1.3, z] as [number, number, number] } }));
const leftPylonBars = pylonZ.map((z) => ({ transform: { position: [-5.18, 1.4, z] as [number, number, number] } }));
const rightPylonBars = pylonZ.map((z) => ({ transform: { position: [5.18, 1.4, z] as [number, number, number] } }));

export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "stage-floor", input: { kind: "material", desc: { color: [0.05, 0.07, 0.13], roughness: 0.85, metalness: 0.15 } } },
      { name: "deck-mat", input: { kind: "material", desc: { color: [0.09, 0.11, 0.19], roughness: 0.48, metalness: 0.35 } } },
      { name: "lane-0-tint", input: { kind: "material", desc: { color: [0.08, 0.17, 0.24], roughness: 0.42, metalness: 0.28 } } },
      { name: "lane-1-tint", input: { kind: "material", desc: { color: [0.08, 0.20, 0.17], roughness: 0.42, metalness: 0.28 } } },
      { name: "lane-2-tint", input: { kind: "material", desc: { color: [0.20, 0.16, 0.09], roughness: 0.42, metalness: 0.28 } } },
      { name: "lane-3-tint", input: { kind: "material", desc: { color: [0.21, 0.09, 0.18], roughness: 0.42, metalness: 0.28 } } },
      { name: "rail-metal", input: { kind: "material", desc: { color: [0.24, 0.28, 0.38], roughness: 0.32, metalness: 0.72 } } },
      { name: "rail-bevel", input: { kind: "material", desc: { color: [0.36, 0.41, 0.54], roughness: 0.26, metalness: 0.78 } } },
      { name: "divider-glow", input: { kind: "material", desc: { color: [0.42, 0.52, 0.74], emissive: [0.24, 0.34, 0.58], emissiveIntensity: 0.9, roughness: 0.25 } } },
      { name: "cyan-neon", input: { kind: "material", desc: { color: [0.16, 0.88, 1.0], emissive: [0.14, 0.84, 1.0], emissiveIntensity: 1.7, roughness: 0.18 } } },
      { name: "rose-neon", input: { kind: "material", desc: { color: [1.0, 0.30, 0.68], emissive: [1.0, 0.24, 0.64], emissiveIntensity: 1.7, roughness: 0.18 } } },
      { name: "gold-strike", input: { kind: "material", desc: { color: [1.0, 0.84, 0.26], emissive: [1.0, 0.76, 0.18], emissiveIntensity: 1.65, roughness: 0.18 } } },
      { name: "pylon-body", input: { kind: "material", desc: { color: [0.13, 0.16, 0.25], roughness: 0.45, metalness: 0.55 } } },

      // Wide concert stage floor
      {
        name: "floor",
        input: {
          kind: "part",
          desc: {
            material: "stage-floor",
            geometry: { kind: "boxGeometry", desc: { width: 46, height: 0.2, depth: 54 } },
            placements: [{ transform: { position: [0, -0.26, -12] } }],
          },
        },
      },
      // Highway deck core
      {
        name: "deck",
        input: {
          kind: "part",
          desc: {
            material: "deck-mat",
            geometry: { kind: "boxGeometry", desc: { width: 7.5, height: 0.24, depth: 36 } },
            placements: [{ transform: { position: [0, -0.12, -12] } }],
          },
        },
      },
      // Four subtle lane tracks
      {
        name: "lane-0-strip",
        input: {
          kind: "part",
          desc: {
            material: "lane-0-tint",
            geometry: { kind: "boxGeometry", desc: { width: 1.56, height: 0.03, depth: 35.4 } },
            placements: [{ transform: { position: [-2.7, 0.01, -12] } }],
          },
        },
      },
      {
        name: "lane-1-strip",
        input: {
          kind: "part",
          desc: {
            material: "lane-1-tint",
            geometry: { kind: "boxGeometry", desc: { width: 1.56, height: 0.03, depth: 35.4 } },
            placements: [{ transform: { position: [-0.9, 0.01, -12] } }],
          },
        },
      },
      {
        name: "lane-2-strip",
        input: {
          kind: "part",
          desc: {
            material: "lane-2-tint",
            geometry: { kind: "boxGeometry", desc: { width: 1.56, height: 0.03, depth: 35.4 } },
            placements: [{ transform: { position: [0.9, 0.01, -12] } }],
          },
        },
      },
      {
        name: "lane-3-strip",
        input: {
          kind: "part",
          desc: {
            material: "lane-3-tint",
            geometry: { kind: "boxGeometry", desc: { width: 1.56, height: 0.03, depth: 35.4 } },
            placements: [{ transform: { position: [2.7, 0.01, -12] } }],
          },
        },
      },
      // Glowing lane divider lines
      {
        name: "lane-dividers",
        input: {
          kind: "part",
          desc: {
            material: "divider-glow",
            geometry: { kind: "boxGeometry", desc: { width: 0.08, height: 0.035, depth: 35.4 } },
            placements: [
              { transform: { position: [-1.8, 0.02, -12] } },
              { transform: { position: [0.0, 0.02, -12] } },
              { transform: { position: [1.8, 0.02, -12] } },
            ],
          },
        },
      },
      // Transverse beat bars along the highway
      {
        name: "beat-bars",
        input: {
          kind: "part",
          desc: {
            material: "divider-glow",
            geometry: { kind: "boxGeometry", desc: { width: 7.2, height: 0.025, depth: 0.09 } },
            placements: beatBarPositions,
          },
        },
      },
      // Glowing gold strike-zone threshold bar (z = +2.6)
      {
        name: "strike-bar",
        input: {
          kind: "part",
          desc: {
            material: "gold-strike",
            geometry: { kind: "boxGeometry", desc: { width: 7.5, height: 0.06, depth: 0.24 } },
            placements: [{ transform: { position: [0, 0.04, 2.6] } }],
          },
        },
      },
      // Beveled left and right metallic rails
      {
        name: "side-rails-base",
        input: {
          kind: "part",
          desc: {
            material: "rail-metal",
            geometry: { kind: "boxGeometry", desc: { width: 0.46, height: 0.46, depth: 36.2 } },
            placements: [
              { transform: { position: [-3.98, 0.14, -12] } },
              { transform: { position: [3.98, 0.14, -12] } },
            ],
          },
        },
      },
      {
        name: "side-rails-bevel",
        input: {
          kind: "part",
          desc: {
            material: "rail-bevel",
            geometry: { kind: "boxGeometry", desc: { width: 0.28, height: 0.16, depth: 36.2 } },
            placements: [
              { transform: { position: [-3.98, 0.42, -12] } },
              { transform: { position: [3.98, 0.42, -12] } },
            ],
          },
        },
      },
      {
        name: "left-rail-neon",
        input: {
          kind: "part",
          desc: {
            material: "cyan-neon",
            geometry: { kind: "boxGeometry", desc: { width: 0.09, height: 0.11, depth: 36.0 } },
            placements: [{ transform: { position: [-3.74, 0.34, -12] } }],
          },
        },
      },
      {
        name: "right-rail-neon",
        input: {
          kind: "part",
          desc: {
            material: "rose-neon",
            geometry: { kind: "boxGeometry", desc: { width: 0.09, height: 0.11, depth: 36.0 } },
            placements: [{ transform: { position: [3.74, 0.34, -12] } }],
          },
        },
      },
      // Stage side pylons + horizon gantry arch
      {
        name: "stage-pylons",
        input: {
          kind: "part",
          desc: {
            material: "pylon-body",
            geometry: { kind: "boxGeometry", desc: { width: 0.72, height: 2.9, depth: 0.72 } },
            placements: [...leftPylons, ...rightPylons],
          },
        },
      },
      {
        name: "left-pylon-lights",
        input: {
          kind: "part",
          desc: {
            material: "cyan-neon",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 2.1, depth: 0.26 } },
            placements: leftPylonBars,
          },
        },
      },
      {
        name: "right-pylon-lights",
        input: {
          kind: "part",
          desc: {
            material: "rose-neon",
            geometry: { kind: "boxGeometry", desc: { width: 0.12, height: 2.1, depth: 0.26 } },
            placements: rightPylonBars,
          },
        },
      },
      {
        name: "horizon-arch-pillars",
        input: {
          kind: "part",
          desc: {
            material: "rail-metal",
            geometry: { kind: "boxGeometry", desc: { width: 0.85, height: 5.8, depth: 0.85 } },
            placements: [
              { transform: { position: [-4.6, 2.7, -29.2] } },
              { transform: { position: [4.6, 2.7, -29.2] } },
            ],
          },
        },
      },
      {
        name: "horizon-arch-beam",
        input: {
          kind: "part",
          desc: {
            material: "gold-strike",
            geometry: { kind: "boxGeometry", desc: { width: 10.2, height: 0.38, depth: 0.52 } },
            placements: [{ transform: { position: [0, 5.45, -29.2] } }],
          },
        },
      },
    ],
  },
});
