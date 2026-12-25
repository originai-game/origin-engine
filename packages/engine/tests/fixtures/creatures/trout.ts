import type { CreatureDesc } from "@origingame/engine";

const across = { x: 0, y: 1, z: 0 };
const spine = (name: string, z: number) => ({ name, reach: { x: 0, y: 0, z: -z }, hinge: across, min: -30, max: 30, swing: 8 });
const rgb = (r: number, g: number, b: number) => ({ r, g, b });
const both = [1, -1];
const membrane = { shaft: { color: rgb(0.2, 0.13, 0.05), width: 0.0011 }, barbs: 0.0016, barbAngle: 90, barbRelief: 0.00006, fray: 0.4 };

/** A brown trout 0.36 m long, in metres and degrees. Its trunk runs from the snout to the root of the tail fin, so a wave down it leaves the head steady. */
export const trout: CreatureDesc = {
  seed: 1,
  cell: 0.0014,
  limbs: [
    {
      name: "trunk", curve: 1, rootEnd: 0.021, tipEnd: 0.006, side: { x: -1, y: 0, z: 0 },
      bones: [
        { ...spine("skull", 0.052), min: -5, max: 5 },
        spine("spine1", 0.036), spine("spine2", 0.036), spine("spine3", 0.036), spine("spine4", 0.036),
        spine("spine5", 0.034), spine("spine6", 0.03), spine("spine7", 0.026),
      ],
      // Before the corner of the mouth it is the upper jaw alone.
      sections: [
        { at: 0, width: 0.0122, height: 0.0126, lift: 0.0022 },
        { at: 0.335, width: 0.015, height: 0.0192, lift: 0.0028 },
        { at: 0.78, width: 0.0178, height: 0.031, lift: -0.0042 },
        { at: 1.15, width: 0.0193, height: 0.035, lift: -0.006 },
        { at: 1.63, width: 0.0208, height: 0.0375, lift: -0.0058 },
        { at: 2.6, width: 0.0224, height: 0.0405, lift: -0.0056 },
        { at: 4.2, width: 0.0214, height: 0.0402, lift: -0.0058 },
        { at: 5.3, width: 0.0182, height: 0.035, lift: -0.006 },
        { at: 6.35, width: 0.0128, height: 0.0268, lift: -0.0055 },
        { at: 7.3, width: 0.0072, height: 0.0184, lift: -0.0035 },
        { at: 8, width: 0.0028, height: 0.0142, lift: -0.001 },
      ],
      masses: [
        ...both.flatMap(s => [
          { at: 0.308, offset: { x: s * 0.0155, y: 0.0002, z: 0 }, radius: { x: 0.0036, y: 0.0088, z: 0.0092 }, blend: 0.0012, kind: "hollow" as const },
          { at: 0.308, offset: { x: s * 0.0091, y: 0.0002, z: 0 }, radius: { x: 0.0062, y: 0.0076, z: 0.0078 }, part: "eye", facing: { x: s, y: 0.06, z: -0.12 }, rings: [
            { around: 27, color: rgb(0.003, 0.003, 0.004), roughness: 0.05 },
            { around: 31, color: rgb(0.62, 0.45, 0.16), roughness: 0.25, metalness: 0.6 },
            { around: 58, color: rgb(0.34, 0.29, 0.17), roughness: 0.3, metalness: 0.5 },
            { around: 180, color: rgb(0.03, 0.026, 0.02), roughness: 0.2 },
          ] },
          // The upper lip's plate runs back past the eye; the gill cover's stands off the shoulder behind it.
          { at: 0.197, offset: { x: s * 0.0098, y: -0.0118, z: 0 }, radius: { x: 0.0026, y: 0.0032, z: 0.019 }, blend: 0.0008 },
          { at: 0.972, offset: { x: s * 0.0092, y: -0.001, z: 0 }, radius: { x: 0.0112, y: 0.0275, z: 0.0275 }, blend: 0.003 },
          { at: 0.723, offset: { x: s * 0.0096, y: -0.004, z: 0 }, radius: { x: 0.0092, y: 0.0215, z: 0.0165 }, blend: 0.004 },
        ]),
      ],
      tones: [
        { at: 0, around: 0, color: rgb(0.1, 0.085, 0.045), roughness: 0.42 },
        { at: 0, around: 120, color: rgb(0.36, 0.3, 0.19), roughness: 0.42 },
        { at: 0.86, around: 0, color: rgb(0.1, 0.085, 0.04), roughness: 0.42 },
        { at: 0.86, around: 55, color: rgb(0.27, 0.225, 0.1), roughness: 0.38, metalness: 0.4 },
        { at: 0.86, around: 110, color: rgb(0.56, 0.5, 0.31), roughness: 0.34, metalness: 0.5 },
        { at: 0.86, around: 160, color: rgb(0.55, 0.51, 0.42), roughness: 0.4, metalness: 0.15 },
        { at: 1.9, around: 0, color: rgb(0.085, 0.076, 0.04), roughness: 0.4 },
        { at: 1.9, around: 45, color: rgb(0.18, 0.155, 0.085), roughness: 0.36, metalness: 0.25 },
        { at: 1.9, around: 95, color: rgb(0.4, 0.35, 0.24), roughness: 0.32, metalness: 0.5 },
        { at: 1.9, around: 145, color: rgb(0.6, 0.56, 0.48), roughness: 0.36, metalness: 0.25 },
        { at: 8, around: 0, color: rgb(0.13, 0.1, 0.04), roughness: 0.32 },
        { at: 8, around: 90, color: rgb(0.33, 0.25, 0.12), roughness: 0.3, metalness: 0.3 },
      ],
      marks: [
        // Pores, and mottling too faint to see as spots.
        { from: 0, to: 8, size: { x: 0.009, y: 0.006 }, spacing: { x: 0.02, y: 0.014 }, stray: 1, ragged: 0.8, soft: 1, color: rgb(0.09, 0.07, 0.025), cover: 0.25 },
        { from: 0, to: 1.75, size: { x: 0.0004, y: 0.0004 }, spacing: { x: 0.0016, y: 0.0016 }, stray: 1, fill: 0.6, soft: 1, color: rgb(0.06, 0.045, 0.02), cover: 0.25, relief: -0.00002 },
        { from: 0, to: 0.08, above: 40, below: 58, size: { x: 0.0013, y: 0.0011 }, color: rgb(0.02, 0.015, 0.01), cover: 0.9, relief: -0.0006 },
        { from: 0.58, to: 1.6, above: 15, below: 85, size: { x: 0.0022, y: 0.0022 }, spacing: { x: 0.013, y: 0.012 }, stray: 0.9, fill: 0.45, soft: 0.5, ragged: 0.25, color: rgb(0.02, 0.016, 0.01), cover: 0.9 },
        { from: 1.55, to: 7.7, above: 6, below: 88, size: { x: 0.0025, y: 0.0025 }, spacing: { x: 0.0118, y: 0.0088 }, stray: 0.8, fill: 0.8, soft: 0.6, ragged: 0.3, color: rgb(0.016, 0.012, 0.008), cover: 0.93, halo: 0.4, haloColor: rgb(0.2, 0.155, 0.07) },
        { from: 1.9, to: 7.9, above: 76, below: 112, size: { x: 0.0021, y: 0.0021 }, spacing: { x: 0.0155, y: 0.0115 }, stray: 0.7, fill: 0.8, soft: 0.6, ragged: 0.25, color: rgb(0.44, 0.045, 0.016), cover: 0.88, halo: 0.35, haloColor: rgb(0.36, 0.3, 0.19) },
        { from: 1.65, to: 8, above: 85, below: 91, size: { x: 0.2, y: 0.0005 }, soft: 1, color: rgb(0.1, 0.075, 0.035), cover: 0.22 },
        // The gill cover's free edge.
        { from: 0.9, to: 1.9, above: 28, below: 172, size: { x: 0.0011, y: 0.05 }, arch: 0.0105, soft: 0.9, color: rgb(0.05, 0.035, 0.015), cover: 0.65, relief: -0.001 },
      ],
      scales: [{ from: 1.62, to: 8, rows: 116, aspect: 0.6, relief: 0.00016, rim: 0.45, glint: 0.55 }],
      blades: [
        { part: "fin", count: 14, web: 1, thick: 0.0011, ...membrane,
          tones: [{ at: 0, color: rgb(0.24, 0.17, 0.07), roughness: 0.35 }, { at: 1, color: rgb(0.2, 0.13, 0.05), roughness: 0.35, opacity: 0.62 }],
          marks: [{ from: 0.05, to: 0.75, size: { x: 0.0022, y: 0.0022 }, spacing: { x: 0.0095, y: 0.0095 }, stray: 0.6, fill: 0.7, soft: 0.6, color: rgb(0.02, 0.015, 0.01) }],
          blades: [
            { at: 3.8, length: 0.026, width: 0.0022, sweep: 26, bend: 14 },
            { at: 4.15, length: 0.044, width: 0.0024, sweep: 32, bend: 16 },
            { at: 5.95, length: 0.021, width: 0.0024, sweep: 46, bend: 12 },
          ] },
        // The adipose fin: a flap without rays.
        { part: "fin", count: 4, web: 1, thick: 0.0026, tones: [{ at: 0, color: rgb(0.16, 0.11, 0.045), roughness: 0.4 }, { at: 1, color: rgb(0.3, 0.12, 0.05), roughness: 0.4, opacity: 0.9 }],
          blades: [
            { at: 7.05, length: 0.022, width: 0.004, sweep: 50, bend: 18 },
            { at: 7.4, length: 0.013, width: 0.004, sweep: 58, bend: 20 },
          ] },
        { part: "fin", count: 11, web: 1, thick: 0.0011, ...membrane, tones: [{ at: 0, color: rgb(0.34, 0.24, 0.1), roughness: 0.35 }, { at: 1, color: rgb(0.32, 0.2, 0.07), roughness: 0.35, opacity: 0.62 }],
          blades: [
            { at: 6.35, around: 180, length: 0.024, width: 0.0022, sweep: 30, bend: 14 },
            { at: 6.6, around: 180, length: 0.034, width: 0.0024, sweep: 36, bend: 14 },
            { at: 7.55, around: 180, length: 0.016, width: 0.0024, sweep: 50, bend: 10 },
          ] },
      ],
    },
    {
      // The lower jaw, shut against the upper one.
      name: "jaw", parent: "skull", along: 0.557, offset: { x: 0, y: -0.021, z: 0 }, blend: 0.0007, tipEnd: 0.0125, lay: -1,
      bones: [{ name: "jaw", reach: { x: 0, y: 0.0066, z: 0.0335 }, hinge: { x: 1, y: 0, z: 0 }, min: 0, max: 30 }],
      sections: [
        { at: 0, width: 0.0148, height: 0.0118 },
        { at: 0.5, width: 0.0128, height: 0.0092 },
        { at: 1, width: 0.0112, height: 0.0066 },
      ],
      tones: [
        { at: 0, around: 0, color: rgb(0.45, 0.39, 0.25), roughness: 0.4, metalness: 0.25 },
        { at: 0, around: 150, color: rgb(0.52, 0.48, 0.4), roughness: 0.42, metalness: 0.1 },
        { at: 1, around: 60, color: rgb(0.2, 0.165, 0.1), roughness: 0.42 },
      ],
    },
    {
      // The plate the tail's rays fan out from.
      name: "caudal", parent: "spine7", offset: { x: 0, y: -0.0145, z: 0.004 }, blend: 0.006,
      bones: [{ name: "caudal", reach: { x: 0, y: 0.028, z: 0 }, hinge: across, min: -40, max: 40, swing: 5 }],
      sections: [
        { at: 0, width: 0.0014, height: 0.0032 },
        { at: 0.5, width: 0.0022, height: 0.0075 },
        { at: 1, width: 0.0014, height: 0.0032 },
      ],
      tones: [{ at: 0.5, around: 90, color: rgb(0.27, 0.2, 0.09), roughness: 0.32, metalness: 0.2 }],
      blades: [
        { part: "fin", count: 21, web: 1, thick: 0.0012, ...membrane, tones: [{ at: 0, color: rgb(0.27, 0.2, 0.09), roughness: 0.35 }, { at: 0.75, color: rgb(0.2, 0.14, 0.06), roughness: 0.35, opacity: 0.72 }, { at: 1, color: rgb(0.3, 0.1, 0.03), roughness: 0.35, opacity: 0.7 }],
          blades: [
            { at: 0, length: 0.042, width: 0.0026, sweep: -44, bend: 14 },
            { at: 0.1, length: 0.054, width: 0.0026, sweep: -36, bend: 14 },
            { at: 0.5, length: 0.042, width: 0.0028, sweep: 0 },
            { at: 0.9, length: 0.054, width: 0.0026, sweep: 36, bend: -14 },
            { at: 1, length: 0.042, width: 0.0026, sweep: 44, bend: -14 },
          ] },
      ],
    },
    {
      name: "pectoral", parent: "spine1", along: 0.55, offset: { x: 0.0112, y: -0.0305, z: 0 }, mirror: true, blend: 0.003, side: { x: 0, y: 1, z: 0 },
      bones: [{ name: "pectoral", reach: { x: 0.0024, y: -0.0025, z: -0.008 }, hinge: across, min: -70, max: 20, swing: 40 }],
      sections: [
        { at: 0, width: 0.0046, height: 0.0018 },
        { at: 1, width: 0.0042, height: 0.0011 },
      ],
      tones: [{ at: 0, around: 0, color: rgb(0.4, 0.29, 0.12), roughness: 0.3, metalness: 0.2 }],
      blades: [
        { part: "fin", count: 13, web: 1, thick: 0.001, ...membrane, tones: [{ at: 0, color: rgb(0.42, 0.28, 0.1), roughness: 0.35 }, { at: 1, color: rgb(0.3, 0.17, 0.055), roughness: 0.35, opacity: 0.62 }],
          blades: [
            { at: 0, around: -90, length: 0.052, width: 0.0022, sweep: 50, bend: 12 },
            { at: 0.86, around: -90, length: 0.024, width: 0.0022, sweep: 88, bend: 6 },
          ] },
      ],
    },
    {
      name: "pelvic", parent: "spine4", along: 0.6, offset: { x: 0.0078, y: -0.0385, z: 0 }, mirror: true, blend: 0.003, side: { x: 0, y: 1, z: 0 },
      bones: [{ name: "pelvic", reach: { x: 0.0025, y: -0.0015, z: -0.007 }, hinge: across, min: -50, max: 20, swing: 40 }],
      sections: [
        { at: 0, width: 0.0036, height: 0.0016 },
        { at: 1, width: 0.0034, height: 0.001 },
      ],
      tones: [{ at: 0, around: 0, color: rgb(0.45, 0.35, 0.2), roughness: 0.3, metalness: 0.2 }],
      blades: [
        { part: "fin", count: 10, web: 1, thick: 0.001, ...membrane, tones: [{ at: 0, color: rgb(0.42, 0.29, 0.11), roughness: 0.35 }, { at: 1, color: rgb(0.32, 0.19, 0.06), roughness: 0.35, opacity: 0.62 }],
          blades: [
            { at: 0, around: -90, length: 0.034, width: 0.0022, sweep: 46, bend: 12 },
            { at: 0.86, around: -90, length: 0.016, width: 0.0022, sweep: 82, bend: 6 },
          ] },
      ],
    },
  ],
};
