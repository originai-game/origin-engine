import { file } from "@origingame/engine/author";

const across = { x: 1, y: 0, z: 0 };

// A two-legged creature grown from its limbs, skinned to its own skeleton:
// og.load.animation answers its bones by the names given here.
export default file.model({ kind: "geometry", desc: { items: [
  { name: "hide", input: { kind: "material", desc: { color: [0.3, 0.22, 0.12], roughness: 0.8 } } },
  { name: "hopper", input: { kind: "creature", desc: {
    cell: 0.012, material: "hide",
    limbs: [
      { name: "trunk",
        bones: [{ name: "hips", reach: { x: 0, y: 0.05, z: 0.2 }, hinge: across, min: -20, max: 20 }, { name: "chest", reach: { x: 0, y: 0.1, z: 0.18 }, hinge: across, min: -30, max: 30 }],
        sections: [{ at: 0, width: 0.07, height: 0.08 }, { at: 1, width: 0.1, height: 0.12 }, { at: 2, width: 0.06, height: 0.06 }] },
      { name: "leg", parent: "hips", along: 0.4, offset: { x: 0.07, y: 0, z: 0 }, mirror: true, foot: true, blend: 0.08,
        bones: [
          { name: "thigh", reach: { x: 0.02, y: -0.16, z: 0.08 }, hinge: across, min: -60, max: 40, swing: 10 },
          { name: "shin", reach: { x: 0, y: -0.18, z: -0.1 }, hinge: across, min: -40, max: 80 },
          { name: "foot", reach: { x: 0, y: -0.02, z: 0.12 }, hinge: across, min: -40, max: 60 },
        ],
        sections: [{ at: 0, width: 0.05, height: 0.07 }, { at: 1, width: 0.035, height: 0.04 }, { at: 2, width: 0.025, height: 0.025 }, { at: 3, width: 0.03, height: 0.018 }] },
    ],
  } } },
] } });
