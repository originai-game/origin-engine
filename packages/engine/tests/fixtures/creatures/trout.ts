import type { CreatureDesc } from "@origingame/engine";

const across = { x: 0, y: 1, z: 0 };
const spine = (name: string, z: number) => ({ name, reach: { x: 0, y: 0, z: -z }, hinge: across, min: -30, max: 30, swing: 8 });

/** A brown trout 0.36 m long, in metres and degrees. Its trunk runs from the snout to the root of the tail fin, so a wave down it leaves the head steady. */
export const trout: CreatureDesc = {
  seed: 1,
  cell: 0.0022,
  limbs: [
    {
      name: "trunk", curve: 1, side: { x: -1, y: 0, z: 0 },
      bones: [
        { ...spine("skull", 0.072), min: -5, max: 5 },
        spine("spine1", 0.036), spine("spine2", 0.036), spine("spine3", 0.036), spine("spine4", 0.036),
        spine("spine5", 0.034), spine("spine6", 0.03), spine("spine7", 0.026),
      ],
      sections: [
        { at: 0, width: 0.0045, height: 0.005, lift: 0.0015 },
        { at: 0.12, width: 0.0088, height: 0.0098, lift: 0.0012 },
        { at: 0.4, width: 0.0148, height: 0.019, lift: 0 },
        { at: 0.75, width: 0.0184, height: 0.0268, lift: -0.001 },
        { at: 1.2, width: 0.0208, height: 0.0325, lift: -0.002 },
        { at: 2.4, width: 0.0222, height: 0.0372, lift: -0.003 },
        { at: 3.6, width: 0.0205, height: 0.0352, lift: -0.002 },
        { at: 4.8, width: 0.0162, height: 0.0278, lift: -0.0005 },
        { at: 6, width: 0.0108, height: 0.0188, lift: 0 },
        { at: 7, width: 0.0068, height: 0.0142, lift: 0 },
        { at: 8, width: 0.0042, height: 0.0158, lift: 0 },
      ],
      masses: [
        { at: 0.36, offset: { x: 0.0136, y: 0.0052, z: 0 }, radius: { x: 0.0048, y: 0.0052, z: 0.0056 }, blend: 0.0015, kind: "hollow" },
        { at: 0.36, offset: { x: -0.0136, y: 0.0052, z: 0 }, radius: { x: 0.0048, y: 0.0052, z: 0.0056 }, blend: 0.0015, kind: "hollow" },
        { at: 0.36, offset: { x: 0.0088, y: 0.0052, z: 0 }, radius: { x: 0.0056, y: 0.0056, z: 0.0056 }, part: "eye" },
        { at: 0.36, offset: { x: -0.0088, y: 0.0052, z: 0 }, radius: { x: 0.0056, y: 0.0056, z: 0.0056 }, part: "eye" },
        // The gill covers stand off the shoulder behind them.
        { at: 0.82, offset: { x: 0.0115, y: -0.003, z: 0 }, radius: { x: 0.0092, y: 0.0195, z: 0.017 }, blend: 0.003 },
        { at: 0.82, offset: { x: -0.0115, y: -0.003, z: 0 }, radius: { x: 0.0092, y: 0.0195, z: 0.017 }, blend: 0.003 },
      ],
      blades: [
        { part: "fin", count: 13, web: 0.97, thick: 0.0011, blades: [
          { at: 3.05, length: 0.026, width: 0.0022, sweep: 38 },
          { at: 3.35, length: 0.039, width: 0.0024, sweep: 42 },
          { at: 4.5, length: 0.02, width: 0.0024, sweep: 52 },
        ] },
        // The adipose fin: a flap without rays.
        { part: "fin", count: 4, web: 1, thick: 0.0026, blades: [
          { at: 6.35, length: 0.013, width: 0.004, sweep: 58 },
          { at: 6.6, length: 0.008, width: 0.004, sweep: 66 },
        ] },
        { part: "fin", count: 10, web: 0.97, thick: 0.0011, blades: [
          { at: 5.75, around: 180, length: 0.028, width: 0.0022, sweep: 34 },
          { at: 6.05, around: 180, length: 0.034, width: 0.0024, sweep: 38 },
          { at: 6.8, around: 180, length: 0.016, width: 0.0024, sweep: 50 },
        ] },
      ],
    },
    {
      // The plate the tail's rays fan out from.
      name: "caudal", parent: "spine7", offset: { x: 0, y: -0.0135, z: -0.001 }, blend: 0.004,
      bones: [{ name: "caudal", reach: { x: 0, y: 0.027, z: 0 }, hinge: across, min: -40, max: 40, swing: 5 }],
      sections: [
        { at: 0, width: 0.0026, height: 0.0045 },
        { at: 0.5, width: 0.003, height: 0.006 },
        { at: 1, width: 0.0026, height: 0.0045 },
      ],
      blades: [
        { part: "fin", count: 19, web: 0.97, thick: 0.0012, blades: [
          { at: 0, length: 0.05, width: 0.0026, sweep: -48 },
          { at: 0.12, length: 0.055, width: 0.0026, sweep: -38 },
          { at: 0.5, length: 0.044, width: 0.0028, sweep: 0 },
          { at: 0.88, length: 0.055, width: 0.0026, sweep: 38 },
          { at: 1, length: 0.05, width: 0.0026, sweep: 48 },
        ] },
      ],
    },
    {
      name: "pectoral", parent: "spine1", along: 0.1, offset: { x: 0.0145, y: -0.0215, z: 0 }, mirror: true, blend: 0.004, side: { x: 0, y: 1, z: 0 },
      bones: [{ name: "pectoral", reach: { x: 0.004, y: -0.002, z: -0.008 }, hinge: across, min: -70, max: 20, swing: 40 }],
      sections: [
        { at: 0, width: 0.0045, height: 0.0026 },
        { at: 1, width: 0.0045, height: 0.0024 },
      ],
      blades: [
        { part: "fin", count: 12, web: 0.97, thick: 0.001, blades: [
          { at: 0.1, around: -90, length: 0.044, width: 0.0022, sweep: 46 },
          { at: 0.9, around: -90, length: 0.02, width: 0.0022, sweep: 84 },
        ] },
      ],
    },
    {
      name: "pelvic", parent: "spine4", along: 0.2, offset: { x: 0.0075, y: -0.031, z: 0 }, mirror: true, blend: 0.004, side: { x: 0, y: 1, z: 0 },
      bones: [{ name: "pelvic", reach: { x: 0.003, y: -0.002, z: -0.007 }, hinge: across, min: -50, max: 20, swing: 40 }],
      sections: [
        { at: 0, width: 0.004, height: 0.0024 },
        { at: 1, width: 0.004, height: 0.0022 },
      ],
      blades: [
        { part: "fin", count: 9, web: 0.97, thick: 0.001, blades: [
          { at: 0.1, around: -90, length: 0.032, width: 0.0022, sweep: 44 },
          { at: 0.9, around: -90, length: 0.015, width: 0.0022, sweep: 80 },
        ] },
      ],
    },
  ],
};
