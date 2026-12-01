import { file } from "@origingame/engine/author";

// Connected 32m x 28m open-world sunlit valley with four distinct landmarks:
// Camp Outpost (south), Sunlit Grove (west), Ancient Ruins (north), Watchtower Ridge (east).
export default file.model({
  kind: "geometry",
  desc: {
    items: [
      { name: "meadow", input: { kind: "material", desc: { color: [0.34, 0.56, 0.34], roughness: 0.94 } } },
      { name: "meadowDark", input: { kind: "material", desc: { color: [0.25, 0.46, 0.28], roughness: 0.95 } } },
      { name: "trail", input: { kind: "material", desc: { color: [0.76, 0.68, 0.52], roughness: 0.9 } } },
      { name: "cobble", input: { kind: "material", desc: { color: [0.64, 0.62, 0.57], roughness: 0.88 } } },
      { name: "cliff", input: { kind: "material", desc: { color: [0.46, 0.45, 0.44], roughness: 0.9 } } },
      { name: "ruinsStone", input: { kind: "material", desc: { color: [0.74, 0.72, 0.66], roughness: 0.82 } } },
      { name: "timber", input: { kind: "material", desc: { color: [0.48, 0.32, 0.2], roughness: 0.86 } } },
      { name: "pine", input: { kind: "material", desc: { color: [0.16, 0.42, 0.24], roughness: 0.88 } } },
      { name: "pineLight", input: { kind: "material", desc: { color: [0.24, 0.52, 0.3], roughness: 0.86 } } },
      { name: "bannerRed", input: { kind: "material", desc: { color: [0.84, 0.28, 0.22], roughness: 0.65 } } },
      { name: "lantern", input: { kind: "material", desc: { color: [1.0, 0.86, 0.48], emissive: [1.0, 0.72, 0.26], emissiveIntensity: 1.4, roughness: 0.3 } } },
      // Valley ground & perimeter ridge embankments.
      {
        name: "ground",
        input: {
          kind: "part",
          desc: {
            material: "meadow",
            geometry: { kind: "boxGeometry", desc: { width: 32, height: 0.3, depth: 28 } },
            placements: [{ transform: { position: [0, -0.15, 0] } }],
          },
        },
      },
      {
        name: "ridge-ns",
        input: {
          kind: "part",
          desc: {
            material: "cliff",
            geometry: { kind: "boxGeometry", desc: { width: 32, height: 1.8, depth: 0.8 } },
            placements: [
              { transform: { position: [0, 0.9, -13.6] } },
              { transform: { position: [0, 0.9, 13.6] } },
            ],
          },
        },
      },
      {
        name: "ridge-ew",
        input: {
          kind: "part",
          desc: {
            material: "cliff",
            geometry: { kind: "boxGeometry", desc: { width: 0.8, height: 1.8, depth: 28 } },
            placements: [
              { transform: { position: [-15.6, 0.9, 0] } },
              { transform: { position: [15.6, 0.9, 0] } },
            ],
          },
        },
      },
      // Sunlit trails linking Camp Outpost -> Crossroads -> Grove / Ruins / Watchtower.
      {
        name: "trail-ns",
        input: {
          kind: "part",
          desc: {
            material: "trail",
            geometry: { kind: "boxGeometry", desc: { width: 2.6, height: 0.04, depth: 15.0 } },
            placements: [{ transform: { position: [0, 0.02, -0.1] } }],
          },
        },
      },
      {
        name: "trail-ew",
        input: {
          kind: "part",
          desc: {
            material: "trail",
            geometry: { kind: "boxGeometry", desc: { width: 17.5, height: 0.04, depth: 2.4 } },
            placements: [{ transform: { position: [0, 0.02, 0.6] } }],
          },
        },
      },
      // Landmark 1: Camp Outpost (South, z = +6.0).
      {
        name: "outpost-plaza",
        input: {
          kind: "part",
          desc: {
            material: "cobble",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 3.6, radiusBottom: 3.9, height: 0.1, radialSegments: 12 } },
            placements: [{ transform: { position: [0, 0.05, 6.2] } }],
          },
        },
      },
      {
        name: "outpost-posts",
        input: {
          kind: "part",
          desc: {
            material: "timber",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.2, radiusBottom: 0.24, height: 3.4, radialSegments: 8 } },
            placements: [
              { transform: { position: [-2.6, 1.7, 4.4] } },
              { transform: { position: [2.6, 1.7, 4.4] } },
            ],
          },
        },
      },
      {
        name: "outpost-lintel",
        input: {
          kind: "part",
          desc: {
            material: "timber",
            geometry: {
              kind: "extrudeGeometry",
              desc: {
                shapes: [{
                  commands: [
                    { op: "moveTo", args: [-3.1, 0] },
                    { op: "lineTo", args: [3.1, 0] },
                    { op: "lineTo", args: [2.8, 0.55] },
                    { op: "lineTo", args: [-2.8, 0.55] },
                    { op: "closePath" },
                  ],
                }],
                depth: 0.45,
                bevelEnabled: true,
                bevelThickness: 0.06,
                bevelSize: 0.06,
                bevelSegments: 2,
              },
            },
            placements: [{ transform: { position: [0, 3.25, 4.18] } }],
          },
        },
      },
      {
        name: "outpost-lanterns",
        input: {
          kind: "part",
          desc: {
            material: "lantern",
            geometry: { kind: "octahedronGeometry", desc: { radius: 0.24, detail: 0 } },
            placements: [
              { transform: { position: [-2.6, 3.05, 4.4] } },
              { transform: { position: [2.6, 3.05, 4.4] } },
            ],
          },
        },
      },
      // Landmark 2: Sunlit Grove (West, x = -7.5, z = 0.6).
      {
        name: "grove-glade",
        input: {
          kind: "part",
          desc: {
            material: "meadowDark",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 4.3, radiusBottom: 4.6, height: 0.08, radialSegments: 16 } },
            placements: [{ transform: { position: [-7.8, 0.04, 0.6] } }],
          },
        },
      },
      {
        name: "grove-trunks",
        input: {
          kind: "part",
          desc: {
            material: "timber",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.22, radiusBottom: 0.34, height: 2.2, radialSegments: 8 } },
            placements: [
              { transform: { position: [-11.2, 1.1, -2.4] } },
              { transform: { position: [-11.5, 1.1, 3.2] } },
              { transform: { position: [-6.4, 1.1, -3.2] } },
              { transform: { position: [-6.0, 1.1, 4.4] } },
              { transform: { position: [-12.2, 1.1, 0.5] } },
            ],
          },
        },
      },
      {
        name: "grove-canopy-low",
        input: {
          kind: "part",
          desc: {
            material: "pine",
            geometry: { kind: "coneGeometry", desc: { radius: 1.55, height: 2.6, radialSegments: 7 } },
            placements: [
              { transform: { position: [-11.2, 2.8, -2.4] } },
              { transform: { position: [-11.5, 2.8, 3.2] } },
              { transform: { position: [-6.4, 2.8, -3.2] } },
              { transform: { position: [-6.0, 2.8, 4.4] } },
              { transform: { position: [-12.2, 2.8, 0.5] } },
            ],
          },
        },
      },
      {
        name: "grove-canopy-top",
        input: {
          kind: "part",
          desc: {
            material: "pineLight",
            geometry: { kind: "coneGeometry", desc: { radius: 1.05, height: 2.1, radialSegments: 7 } },
            placements: [
              { transform: { position: [-11.2, 4.2, -2.4] } },
              { transform: { position: [-11.5, 4.2, 3.2] } },
              { transform: { position: [-6.4, 4.2, -3.2] } },
              { transform: { position: [-6.0, 4.2, 4.4] } },
              { transform: { position: [-12.2, 4.2, 0.5] } },
            ],
          },
        },
      },
      {
        name: "grove-boulders",
        input: {
          kind: "part",
          desc: {
            material: "cliff",
            geometry: { kind: "dodecahedronGeometry", desc: { radius: 0.72, detail: 0 } },
            placements: [
              { transform: { position: [-9.2, 0.45, -2.1] } },
              { transform: { position: [-9.4, 0.45, 3.4] } },
              { transform: { position: [5.4, 0.45, 4.6] } },
            ],
          },
        },
      },
      // Landmark 3: Ancient Ruins (North, x = 0, z = -6.2).
      {
        name: "ruins-dais",
        input: {
          kind: "part",
          desc: {
            material: "ruinsStone",
            geometry: { kind: "boxGeometry", desc: { width: 8.8, height: 0.12, depth: 6.4 } },
            placements: [{ transform: { position: [0, 0.06, -6.8] } }],
          },
        },
      },
      {
        name: "ruins-columns",
        input: {
          kind: "part",
          desc: {
            material: "ruinsStone",
            geometry: { kind: "cylinderGeometry", desc: { radiusTop: 0.36, radiusBottom: 0.44, height: 3.6, radialSegments: 10 } },
            placements: [
              { transform: { position: [-3.4, 1.8, -4.6] } },
              { transform: { position: [3.4, 1.8, -4.6] } },
              { transform: { position: [-3.4, 1.8, -9.2] } },
              { transform: { position: [3.4, 1.8, -9.2] } },
            ],
          },
        },
      },
      {
        name: "ruins-sanctum-arch",
        input: {
          kind: "part",
          desc: {
            material: "ruinsStone",
            geometry: {
              kind: "extrudeGeometry",
              desc: {
                shapes: [{
                  commands: [
                    { op: "moveTo", args: [-3.8, 0] },
                    { op: "lineTo", args: [3.8, 0] },
                    { op: "lineTo", args: [3.3, 0.85] },
                    { op: "lineTo", args: [0, 1.45] },
                    { op: "lineTo", args: [-3.3, 0.85] },
                    { op: "closePath" },
                  ],
                }],
                depth: 0.7,
                bevelEnabled: true,
                bevelThickness: 0.08,
                bevelSize: 0.08,
                bevelSegments: 2,
              },
            },
            placements: [{ transform: { position: [0, 3.55, -9.55] } }],
          },
        },
      },
      // Landmark 4: Watchtower Ridge (East, x = +7.5, z = 0.6).
      {
        name: "watchtower-pad",
        input: {
          kind: "part",
          desc: {
            material: "cobble",
            geometry: { kind: "boxGeometry", desc: { width: 7.4, height: 0.12, depth: 6.8 } },
            placements: [{ transform: { position: [8.4, 0.06, 0.6] } }],
          },
        },
      },
      {
        name: "watchtower-keep",
        input: {
          kind: "part",
          desc: {
            material: "cliff",
            geometry: {
              kind: "extrudeGeometry",
              desc: {
                shapes: [{
                  commands: [
                    { op: "moveTo", args: [-1.45, 0] },
                    { op: "lineTo", args: [1.45, 0] },
                    { op: "lineTo", args: [1.2, 5.2] },
                    { op: "lineTo", args: [-1.2, 5.2] },
                    { op: "closePath" },
                  ],
                }],
                depth: 2.2,
                bevelEnabled: true,
                bevelThickness: 0.1,
                bevelSize: 0.1,
                bevelSegments: 2,
              },
            },
            placements: [{ transform: { position: [11.2, 0, -0.5] } }],
          },
        },
      },
      {
        name: "watchtower-crown",
        input: {
          kind: "part",
          desc: {
            material: "ruinsStone",
            geometry: { kind: "boxGeometry", desc: { width: 3.1, height: 0.55, depth: 2.9 } },
            placements: [{ transform: { position: [11.2, 5.45, 0.6] } }],
          },
        },
      },
      {
        name: "watchtower-banner",
        input: {
          kind: "part",
          desc: {
            material: "bannerRed",
            geometry: { kind: "boxGeometry", desc: { width: 0.14, height: 1.8, depth: 0.75 } },
            placements: [{ transform: { position: [9.62, 4.1, 0.6] } }],
          },
        },
      },
    ],
  },
});
