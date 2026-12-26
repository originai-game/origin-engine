import type { CreatureDesc } from "@origingame/engine";

const across = { x: 0, y: 1, z: 0 };
const spine = (name: string, z: number) => ({ name, reach: { x: 0, y: 0, z: -z }, hinge: across, min: -25, max: 25, swing: 8 });
const rgb = (r: number, g: number, b: number) => ({ r, g, b });
const both = [1, -1];
const orange = rgb(0.76, 0.17, 0.008), amber = rgb(0.82, 0.3, 0.012), white = rgb(0.84, 0.87, 0.9), black = rgb(0.006, 0.006, 0.007);
const vane = { web: 1, thick: 0.00032, shaft: { color: rgb(0.6, 0.16, 0.008), width: 0.00017 }, margin: { color: black, width: 0.0012 }, marginStrength: 1, barbs: 0.0005, barbAngle: 90, barbRelief: 0.00001, fray: 0.3 };
const flame = [{ at: 0, color: orange, roughness: 0.4 }, { at: 1, color: amber, roughness: 0.4, opacity: 0.78 }];
const bar = { color: white, roughness: 0.4, soft: 0.05, ragged: 0.06, halo: 0.22, haloColor: black };

/** An ocellaris clownfish 0.085 m long, in metres and degrees: the trout's limbs, short and deep, with rounded fins and bars. */
export const clownfish: CreatureDesc = {
  seed: 1,
  cell: 0.0004,
  limbs: [
    {
      name: "trunk", curve: 1, rootEnd: 0.0084, tipEnd: 0.0032, side: { x: -1, y: 0, z: 0 },
      bones: [
        { ...spine("skull", 0.0081), min: -5, max: 5 },
        spine("spine1", 0.0085), spine("spine2", 0.0085), spine("spine3", 0.008), spine("spine4", 0.0075),
        spine("spine5", 0.007), spine("spine6", 0.007), spine("spine7", 0.0064),
      ],
      sections: [
        { at: 0, width: 0.0062, height: 0.0098, lift: 0 },
        { at: 0.58, width: 0.0074, height: 0.0123, lift: -0.0004 },
        { at: 1.14, width: 0.0081, height: 0.0142, lift: -0.0005 },
        { at: 1.74, width: 0.0085, height: 0.016, lift: 0.0002 },
        { at: 2.89, width: 0.0084, height: 0.0165, lift: 0.0006 },
        { at: 4.5, width: 0.0072, height: 0.0148, lift: 0.0008 },
        { at: 5.77, width: 0.0053, height: 0.0108, lift: 0.0007 },
        { at: 7.09, width: 0.0031, height: 0.0063, lift: 0.0009 },
        { at: 8, width: 0.0007, height: 0.0052, lift: 0.0008 },
      ],
      masses: [
        // The mouth, a little open, turned up towards its lips.
        { at: 0, offset: { x: 0, y: -0.0011, z: -0.0068 }, radius: { x: 0.0042, y: 0.00055, z: 0.003 }, blend: 0.0005, kind: "hollow", rings: [{ color: rgb(0.09, 0.014, 0.004), roughness: 0.5 }] },
        // Its lips.
        { at: 0, offset: { x: 0, y: -0.0001, z: -0.0066 }, radius: { x: 0.0029, y: 0.0008, z: 0.0018 }, blend: 0.0007 },
        { at: 0, offset: { x: 0, y: -0.0021, z: -0.0063 }, radius: { x: 0.0027, y: 0.0008, z: 0.0017 }, blend: 0.0007 },
        ...both.flatMap(s => [
          { at: 0.38, offset: { x: s * 0.0076, y: 0.0044, z: 0 }, radius: { x: 0.0013, y: 0.0028, z: 0.0028 }, blend: 0.0005, kind: "hollow" as const },
          { at: 0.38, offset: { x: s * 0.0045, y: 0.0044, z: 0 }, radius: { x: 0.0024, y: 0.0027, z: 0.0027 }, part: "eye", facing: { x: s, y: 0.1, z: -0.12 }, rings: [
            { around: 27, color: rgb(0.002, 0.002, 0.003), roughness: 0.05 },
            { around: 34, color: rgb(0.5, 0.2, 0.03), roughness: 0.2, metalness: 0.4 },
            { around: 62, color: rgb(0.7, 0.17, 0.012), roughness: 0.25 },
            { around: 180, color: rgb(0.05, 0.02, 0.01), roughness: 0.2 },
          ] },
          { at: 1.02, offset: { x: s * 0.0035, y: -0.0008, z: 0 }, radius: { x: 0.0046, y: 0.0098, z: 0.0072 }, blend: 0.002 },
        ]),
      ],
      tones: [
        { at: 0, around: 0, color: rgb(0.5, 0.1, 0.009), roughness: 0.48 },
        { at: 0, around: 110, color: rgb(0.7, 0.18, 0.014), roughness: 0.46 },
        { at: 1, around: 0, color: rgb(0.66, 0.13, 0.006), roughness: 0.42 },
        { at: 1, around: 100, color: orange, roughness: 0.4 },
        { at: 1, around: 170, color: amber, roughness: 0.42 },
        { at: 7.5, around: 0, color: rgb(0.7, 0.14, 0.006), roughness: 0.42 },
        { at: 7.5, around: 120, color: orange, roughness: 0.4 },
        { at: 7.8, around: 0, color: white, roughness: 0.4 },
      ],
      marks: [
        // Uneven pigment, and pores.
        { from: 0, to: 8, size: { x: 0.0026, y: 0.002 }, spacing: { x: 0.0052, y: 0.0042 }, stray: 1, soft: 1, ragged: 0.8, color: rgb(0.42, 0.055, 0.003), cover: 0.38 },
        { from: 0, to: 8, size: { x: 0.0016, y: 0.0012 }, spacing: { x: 0.0048, y: 0.0036 }, stray: 1, soft: 1, ragged: 0.8, color: rgb(0.88, 0.33, 0.03), cover: 0.25 },
        { from: 0.1, to: 1.3, size: { x: 0.00011, y: 0.00011 }, spacing: { x: 0.0005, y: 0.0005 }, stray: 1, fill: 0.7, soft: 1, color: rgb(0.3, 0.05, 0.004), cover: 0.3, relief: -0.000005 },
        { from: 0, to: 0.06, above: 38, below: 52, size: { x: 0.0003, y: 0.0003 }, color: rgb(0.08, 0.02, 0.003), relief: -0.0002 },
        { from: 0, to: 1.265, size: { x: 0.0034, y: 0.06 }, arch: 0.0078, ...bar },
        { from: 1.54, to: 6.92, size: { x: 0.0048, y: 0.07 }, arch: -0.005, ...bar },
        { from: 7.2, to: 8, size: { x: 0.0078, y: 0.04 }, arch: -0.001, ...bar },
        { from: 0.9, to: 1.5, above: 40, below: 165, size: { x: 0.0003, y: 0.02 }, arch: 0.0028, soft: 0.9, color: rgb(0.3, 0.07, 0.01), cover: 0.35, relief: -0.00025 },
      ],
      scales: [{ from: 1.3, to: 7.7, rows: 76, aspect: 0.65, relief: 0.000035, rim: 0.2, glint: 0.3 }],
      blades: [
        { part: "fin", count: 27, ...vane, tones: flame, marks: [{ size: { x: 0.05, y: 0.0026 }, ...bar }], blades: [
          { at: 1.5, length: 0.007, width: 0.0006, sweep: 22, bend: 14 },
          { at: 2.3, length: 0.0125, width: 0.0006, sweep: 34, bend: 14 },
          { at: 4.35, length: 0.0062, width: 0.0006, sweep: 40, bend: 14 },
          { at: 5.4, length: 0.0125, width: 0.0006, sweep: 36, bend: 18 },
          { at: 6.35, length: 0.0125, width: 0.0006, sweep: 46, bend: 18 },
          { at: 7, length: 0.007, width: 0.0006, sweep: 58, bend: 14 },
        ] },
        { part: "fin", count: 14, ...vane, tones: flame, blades: [
          { at: 5.15, around: 180, length: 0.007, width: 0.0006, sweep: 26, bend: 14 },
          { at: 5.8, around: 180, length: 0.0125, width: 0.0006, sweep: 34, bend: 16 },
          { at: 6.95, around: 180, length: 0.008, width: 0.0006, sweep: 54, bend: 14 },
        ] },
      ],
    },
    {
      name: "caudal", parent: "spine7", offset: { x: 0, y: -0.0044, z: 0.0026 }, blend: 0.0022,
      bones: [{ name: "caudal", reach: { x: 0, y: 0.0088, z: 0 }, hinge: across, min: -40, max: 40, swing: 5 }],
      sections: [
        { at: 0, width: 0.0006, height: 0.0012 },
        { at: 0.5, width: 0.0008, height: 0.0038 },
        { at: 1, width: 0.0006, height: 0.0012 },
      ],
      tones: [{ at: 0, around: 0, color: white, roughness: 0.4 }],
      blades: [
        { part: "fin", count: 17, ...vane, tones: [{ at: 0.14, color: white, roughness: 0.4 }, { at: 0.18, color: black, roughness: 0.4 }, { at: 0.27, color: black, roughness: 0.4 }, { at: 0.3, color: orange, roughness: 0.4 }, { at: 1, color: amber, roughness: 0.4, opacity: 0.9 }], shaft: { color: rgb(0.62, 0.13, 0.006), width: 0.0001 }, blades: [
          { at: 0, length: 0.0125, width: 0.0007, sweep: -30, bend: 10 },
          { at: 0.5, length: 0.0175, width: 0.0007, sweep: 0 },
          { at: 1, length: 0.0125, width: 0.0007, sweep: 30, bend: -10 },
        ] },
      ],
    },
    {
      name: "pectoral", parent: "spine2", along: 0.1, offset: { x: 0.0062, y: -0.0062, z: 0 }, mirror: true, blend: 0.001, side: { x: 0, y: 1, z: 0 },
      bones: [{ name: "pectoral", reach: { x: 0.0014, y: 0, z: -0.0024 }, hinge: across, min: -70, max: 20, swing: 40 }],
      sections: [
        { at: 0, width: 0.0026, height: 0.0008 },
        { at: 1, width: 0.0026, height: 0.0005 },
      ],
      tones: [{ at: 0, around: 0, color: orange, roughness: 0.4 }],
      blades: [
        { part: "fin", count: 16, ...vane, tones: flame, blades: [
          { at: 0, around: -90, length: 0.0095, width: 0.0006, sweep: 20 },
          { at: 0.5, around: -90, length: 0.0165, width: 0.0006, sweep: 72 },
          { at: 1, around: -90, length: 0.0125, width: 0.0006, sweep: 118 },
        ] },
      ],
    },
    {
      name: "pelvic", parent: "spine1", along: 0.7, offset: { x: 0.003, y: -0.0136, z: 0 }, mirror: true, blend: 0.001, side: { x: 0, y: 1, z: 0 },
      bones: [{ name: "pelvic", reach: { x: 0.0006, y: -0.0008, z: -0.002 }, hinge: across, min: -50, max: 20, swing: 40 }],
      sections: [
        { at: 0, width: 0.0014, height: 0.0007 },
        { at: 1, width: 0.0014, height: 0.0005 },
      ],
      tones: [{ at: 0, around: 0, color: amber, roughness: 0.4 }],
      blades: [
        { part: "fin", count: 9, ...vane, tones: flame, blades: [
          { at: 0.1, around: -90, length: 0.0135, width: 0.0006, sweep: 40, bend: 14 },
          { at: 0.9, around: -90, length: 0.0095, width: 0.0006, sweep: 78, bend: 10 },
        ] },
      ],
    },
  ],
};
