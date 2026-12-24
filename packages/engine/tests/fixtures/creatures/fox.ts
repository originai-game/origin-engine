import type { CreatureDesc } from "@origingame/engine";

/** A red fox in metres and degrees: its skin, which its coat then gives its outline. */
export const fox: CreatureDesc = {
  seed: 1,
  cell: 0.0036,
  limbs: [
    {
      name: "trunk", lay: -1,
      bones: [
        { name: "pelvis", reach: { x: 0, y: 0.006, z: 0.085 }, min: -20, max: 20, swing: 15 },
        { name: "loin", reach: { x: 0, y: 0.004, z: 0.095 }, min: -20, max: 20, swing: 15 },
        { name: "ribs", reach: { x: 0, y: -0.006, z: 0.11 }, min: -20, max: 20, swing: 15 },
        { name: "chest", reach: { x: 0, y: -0.006, z: 0.09 }, min: -20, max: 20, swing: 15 },
      ],
      sections: [
        { at: 0, width: 0.032, height: 0.042, lift: -0.01, coat: 0.03, stand: 30, density: 0.6 },
        { at: 0.35, width: 0.04, height: 0.05, lift: -0.01, coat: 0.03, stand: 30, density: 0.6 },
        { at: 1, width: 0.043, height: 0.052, lift: -0.007, coat: 0.028, stand: 30, density: 0.6 },
        { at: 1.6, width: 0.043, height: 0.053, lift: -0.007, coat: 0.026, stand: 30, density: 0.6 },
        { at: 2.4, width: 0.047, height: 0.061, lift: -0.011, coat: 0.026, stand: 30, density: 0.6 },
        { at: 3.1, width: 0.045, height: 0.062, lift: -0.009, coat: 0.028, stand: 30, density: 0.6 },
        { at: 3.6, width: 0.04, height: 0.055, lift: -0.003, coat: 0.034, stand: 30, density: 0.6 },
        { at: 4, width: 0.032, height: 0.04, lift: 0.004, coat: 0.04, stand: 30, density: 0.6 },
      ],
    },
    {
      name: "neck", parent: "chest", along: 0.55, offset: { x: 0, y: 0.012, z: 0 }, blend: 0.05, lay: -1,
      bones: [
        { name: "neck1", reach: { x: 0, y: 0.04, z: 0.056 }, min: -35, max: 35, swing: 30 },
        { name: "neck2", reach: { x: 0, y: 0.042, z: 0.04 }, min: -35, max: 35, swing: 30 },
      ],
      sections: [
        { at: 0, width: 0.042, height: 0.058, lift: -0.004, coat: 0.036, stand: 40, density: 0.7 },
        { at: 1, width: 0.034, height: 0.043, lift: -0.002, coat: 0.036, stand: 40, density: 0.7 },
        { at: 1.6, width: 0.031, height: 0.035, lift: -0.002, coat: 0.03, stand: 40, density: 0.7 },
        { at: 2, width: 0.024, height: 0.024, lift: -0.004, coat: 0.026, stand: 30, density: 0.7 },
      ],
    },
    {
      name: "head", parent: "neck2", offset: { x: 0, y: 0.004, z: -0.006 }, blend: 0.018, lay: -1,
      bones: [
        { name: "head", reach: { x: 0, y: -0.03, z: 0.136 }, min: -40, max: 40, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.028, height: 0.026, lift: -0.004, coat: 0.018, stand: 30 },
        { at: 0.2, width: 0.038, height: 0.033, lift: -0.001, coat: 0.015, stand: 30 },
        { at: 0.38, width: 0.036, height: 0.031, lift: -0.001, coat: 0.008, stand: 30 },
        { at: 0.53, width: 0.0235, height: 0.0225, lift: -0.005, coat: 0.007, stand: 12 },
        { at: 0.72, width: 0.0155, height: 0.015, lift: -0.006, coat: 0.004, stand: 12 },
        { at: 0.92, width: 0.0115, height: 0.011, lift: -0.004, coat: 0.002, stand: 12 },
        { at: 1, width: 0.008, height: 0.008, lift: -0.003, density: 0 },
      ],
      masses: [
        { at: 0.3, offset: { x: 0.026, y: -0.012, z: 0 }, radius: { x: 0.016, y: 0.017, z: 0.028 }, blend: 0.014 },
        { at: 0.3, offset: { x: -0.026, y: -0.012, z: 0 }, radius: { x: 0.016, y: 0.017, z: 0.028 }, blend: 0.014 },
        { at: 0.47, offset: { x: 0.0185, y: 0.0115, z: 0 }, radius: { x: 0.0065, y: 0.0052, z: 0.0085 }, blend: 0.004, kind: "hollow" },
        { at: 0.47, offset: { x: -0.0185, y: 0.0115, z: 0 }, radius: { x: 0.0065, y: 0.0052, z: 0.0085 }, blend: 0.004, kind: "hollow" },
        { at: 0.47, offset: { x: 0.0128, y: 0.0112, z: 0 }, radius: { x: 0.0092, y: 0.0092, z: 0.0092 }, part: "eye" },
        { at: 0.47, offset: { x: -0.0128, y: 0.0112, z: 0 }, radius: { x: 0.0092, y: 0.0092, z: 0.0092 }, part: "eye" },
        { at: 1, offset: { x: 0, y: 0.0025, z: 0.002 }, radius: { x: 0.0072, y: 0.0054, z: 0.005 }, part: "nose" },
      ],
    },
    {
      name: "jaw", parent: "head", along: 0.38, offset: { x: 0, y: -0.0165, z: 0 }, blend: 0.004, lay: -1,
      bones: [
        { name: "jaw", reach: { x: 0, y: -0.014, z: 0.072 }, max: 6, swing: 2 },
      ],
      sections: [
        { at: 0, width: 0.018, height: 0.01, coat: 0.008, stand: 20 },
        { at: 0.5, width: 0.0105, height: 0.0065, coat: 0.003, stand: 10 },
        { at: 1, width: 0.0065, height: 0.0045, coat: 0.001, stand: 10 },
      ],
    },
    {
      name: "ear", parent: "head", along: 0.13, offset: { x: 0.024, y: 0.018, z: 0 }, mirror: true, blend: 0.014, side: { x: 0.85, y: -0.25, z: -0.42 },
      bones: [
        { name: "ear", reach: { x: 0.024, y: 0.066, z: -0.002 }, min: -30, max: 30, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.024, height: 0.0145, coat: 0.012, stand: 15 },
        { at: 0.3, width: 0.0265, height: 0.0095, coat: 0.008, stand: 15 },
        { at: 0.65, width: 0.0185, height: 0.0068, coat: 0.006, stand: 15 },
        { at: 0.9, width: 0.0082, height: 0.0048, coat: 0.004, stand: 15 },
        { at: 1, width: 0.0036, height: 0.0036, coat: 0.003, stand: 15 },
      ],
      masses: [
        { at: 0.42, offset: { x: 0, y: -0.0085, z: 0 }, radius: { x: 0.0185, y: 0.0075, z: 0.026 }, blend: 0.005, kind: "hollow" },
      ],
    },
    {
      name: "tail", parent: "pelvis", along: 0, offset: { x: 0, y: 0.014, z: 0.012 }, side: { x: -1, y: 0, z: 0 }, blend: 0.022, curve: 1,
      bones: [
        { name: "tail1", reach: { x: 0, y: -0.022, z: -0.06 }, min: -50, max: 50, swing: 40 },
        { name: "tail2", reach: { x: 0, y: -0.04, z: -0.058 }, min: -40, max: 40, swing: 40 },
        { name: "tail3", reach: { x: 0, y: -0.046, z: -0.056 }, min: -40, max: 40, swing: 40 },
        { name: "tail4", reach: { x: 0, y: -0.036, z: -0.064 }, min: -40, max: 40, swing: 40 },
        { name: "tail5", reach: { x: 0, y: -0.026, z: -0.078 }, min: -40, max: 40, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.016, height: 0.016, coat: 0.026, stand: 35, density: 0.8 },
        { at: 0.6, width: 0.012, height: 0.012, coat: 0.038, stand: 50, density: 0.8 },
        { at: 1.6, width: 0.01, height: 0.01, coat: 0.056, stand: 50, density: 0.8 },
        { at: 3, width: 0.008, height: 0.008, coat: 0.066, stand: 50, density: 0.8 },
        { at: 4, width: 0.006, height: 0.006, coat: 0.06, stand: 40, density: 0.9 },
        { at: 5, width: 0.004, height: 0.004, coat: 0.045, stand: 15 },
      ],
    },
    {
      name: "foreleg", parent: "ribs", along: 0.92, offset: { x: 0.028, y: 0.03, z: 0 }, mirror: true, foot: true, blend: 0.034,
      bones: [
        { name: "scapula", reach: { x: 0.008, y: -0.082, z: 0.04 }, min: -25, max: 25, swing: 8 },
        { name: "humerus", reach: { x: 0.003, y: -0.0632, z: -0.05 }, min: -45, max: 50, swing: 8 },
        { name: "radius", reach: { x: -0.003, y: -0.118, z: 0.006 }, min: -100, max: 40, swing: 5 },
        { name: "metacarpus", reach: { x: 0, y: -0.04, z: 0.008 }, min: -40, max: 90, swing: 8 },
        { name: "forepaw", reach: { x: 0, y: -0.014, z: 0.022 }, min: -80, max: 60, swing: 8 },
      ],
      sections: [
        { at: 0, width: 0.01, height: 0.026, coat: 0.026, stand: 25, density: 0.7 },
        { at: 0.6, width: 0.016, height: 0.036, coat: 0.024, stand: 25, density: 0.7 },
        { at: 1, width: 0.018, height: 0.03, coat: 0.022, stand: 25, density: 0.7 },
        { at: 1.5, width: 0.0165, height: 0.027, coat: 0.018, stand: 25, density: 0.7 },
        { at: 2, width: 0.0135, height: 0.022, coat: 0.012, stand: 12, density: 0.7 },
        { at: 2.35, width: 0.0115, height: 0.0165, coat: 0.009, stand: 12, density: 0.7 },
        { at: 3, width: 0.0088, height: 0.0098, coat: 0.007, stand: 12, density: 0.7 },
        { at: 3.5, width: 0.0085, height: 0.0092, coat: 0.006, stand: 12, density: 0.7 },
        { at: 4, width: 0.011, height: 0.011, coat: 0.006, stand: 12, density: 0.7 },
        { at: 4.5, width: 0.013, height: 0.0105, coat: 0.005, stand: 12, density: 0.7 },
        { at: 5, width: 0.0095, height: 0.007, coat: 0.003, stand: 12, density: 0.7 },
      ],
      masses: [
        { at: 1.3, offset: { x: 0.001, y: -0.027, z: 0 }, radius: { x: 0.0145, y: 0.023, z: 0.036 }, blend: 0.034 },
        { at: 2, offset: { x: 0, y: -0.014, z: -0.004 }, radius: { x: 0.007, y: 0.0095, z: 0.013 }, blend: 0.012 },
        { at: 4.62, offset: { x: 0.0112, y: -0.001, z: 0 }, radius: { x: 0.0052, y: 0.0075, z: 0.01 }, blend: 0.002 },
        { at: 4.62, offset: { x: -0.0112, y: -0.001, z: 0 }, radius: { x: 0.0052, y: 0.0075, z: 0.01 }, blend: 0.002 },
        { at: 4.8, offset: { x: 0.0042, y: 0, z: 0.004 }, radius: { x: 0.005, y: 0.0076, z: 0.0105 }, blend: 0.002 },
        { at: 4.8, offset: { x: -0.0042, y: 0, z: 0.004 }, radius: { x: 0.005, y: 0.0076, z: 0.0105 }, blend: 0.002 },
      ],
    },
    {
      name: "hindleg", parent: "pelvis", along: 0.18, offset: { x: 0.022, y: -0.006, z: 0 }, mirror: true, foot: true, blend: 0.055,
      bones: [
        { name: "femur", reach: { x: 0.012, y: -0.086, z: 0.05 }, min: -60, max: 50, swing: 10 },
        { name: "tibia", reach: { x: 0, y: -0.092, z: -0.082 }, min: -50, max: 90, swing: 5 },
        { name: "metatarsus", reach: { x: 0, y: -0.086, z: 0.012 }, min: -90, max: 50, swing: 5 },
        { name: "hindpaw", reach: { x: 0, y: -0.014, z: 0.025 }, min: -80, max: 70, swing: 8 },
      ],
      sections: [
        { at: 0, width: 0.018, height: 0.038, coat: 0.028, stand: 25, density: 0.7 },
        { at: 0.45, width: 0.021, height: 0.044, lift: -0.006, coat: 0.026, stand: 25, density: 0.7 },
        { at: 0.78, width: 0.0195, height: 0.036, lift: -0.002, coat: 0.022, stand: 25, density: 0.7 },
        { at: 1, width: 0.017, height: 0.028, lift: 0.002, coat: 0.018, stand: 25, density: 0.7 },
        { at: 1.4, width: 0.0145, height: 0.0225, lift: -0.002, coat: 0.013, stand: 12, density: 0.7 },
        { at: 1.85, width: 0.009, height: 0.0115, coat: 0.008, stand: 12, density: 0.7 },
        { at: 2.05, width: 0.009, height: 0.0125, lift: -0.001, coat: 0.007, stand: 12, density: 0.7 },
        { at: 2.5, width: 0.0082, height: 0.0098, coat: 0.006, stand: 12, density: 0.7 },
        { at: 3, width: 0.0105, height: 0.0108, coat: 0.006, stand: 12, density: 0.7 },
        { at: 3.5, width: 0.0125, height: 0.0104, coat: 0.005, stand: 12, density: 0.7 },
        { at: 4, width: 0.0092, height: 0.007, coat: 0.003, stand: 12, density: 0.7 },
      ],
      masses: [
        { at: 2, offset: { x: 0, y: -0.0085, z: -0.004 }, radius: { x: 0.006, y: 0.0085, z: 0.013 }, blend: 0.008 },
        { at: 3.6, offset: { x: 0.0108, y: -0.001, z: 0 }, radius: { x: 0.005, y: 0.0073, z: 0.01 }, blend: 0.002 },
        { at: 3.6, offset: { x: -0.0108, y: -0.001, z: 0 }, radius: { x: 0.005, y: 0.0073, z: 0.01 }, blend: 0.002 },
        { at: 3.78, offset: { x: 0.004, y: 0, z: 0.004 }, radius: { x: 0.0048, y: 0.0074, z: 0.0105 }, blend: 0.002 },
        { at: 3.78, offset: { x: -0.004, y: 0, z: 0.004 }, radius: { x: 0.0048, y: 0.0074, z: 0.0105 }, blend: 0.002 },
      ],
    },
  ],
};
