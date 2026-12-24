import type { CreatureDesc } from "@origingame/engine";

/** A young stag, in metres and degrees. */
export const deer: CreatureDesc = {
  seed: 1,
  cell: 0.0075,
  limbs: [
    {
      name: "trunk", lay: -1,
      bones: [
        { name: "pelvis", reach: { x: 0, y: 0.012, z: 0.2 }, min: -20, max: 20, swing: 15 },
        { name: "loin", reach: { x: 0, y: 0, z: 0.22 }, min: -20, max: 20, swing: 15 },
        { name: "ribs", reach: { x: 0, y: -0.012, z: 0.25 }, min: -20, max: 20, swing: 15 },
        { name: "chest", reach: { x: 0, y: -0.012, z: 0.2 }, min: -20, max: 20, swing: 15 },
      ],
      sections: [
        { at: 0, width: 0.078, height: 0.104, lift: -0.026, coat: 0.022, stand: 16, density: 0.7 },
        { at: 0.4, width: 0.102, height: 0.128, lift: -0.022, coat: 0.022, stand: 16, density: 0.7 },
        { at: 1, width: 0.106, height: 0.126, lift: -0.014, coat: 0.02, stand: 16, density: 0.7 },
        { at: 1.6, width: 0.116, height: 0.14, lift: -0.024, coat: 0.02, stand: 16, density: 0.7 },
        { at: 2.3, width: 0.12, height: 0.158, lift: -0.036, coat: 0.022, stand: 16, density: 0.7 },
        { at: 3, width: 0.106, height: 0.156, lift: -0.03, coat: 0.024, stand: 16, density: 0.7 },
        { at: 3.55, width: 0.088, height: 0.13, lift: -0.01, coat: 0.028, stand: 16, density: 0.7 },
        { at: 4, width: 0.068, height: 0.092, lift: 0.012, coat: 0.03, stand: 16, density: 0.7 },
      ],
    },
    {
      name: "neck", parent: "chest", along: 0.45, offset: { x: 0, y: 0.022, z: 0 }, blend: 0.11, lay: -1,
      bones: [
        { name: "neck1", reach: { x: 0, y: 0.16, z: 0.13 }, min: -30, max: 30, swing: 25 },
        { name: "neck2", reach: { x: 0, y: 0.17, z: 0.09 }, min: -30, max: 30, swing: 25 },
        { name: "neck3", reach: { x: 0, y: 0.11, z: 0.04 }, min: -30, max: 30, swing: 25 },
      ],
      sections: [
        { at: 0, width: 0.084, height: 0.14, lift: -0.01, coat: 0.032, stand: 20, density: 0.8 },
        { at: 1, width: 0.06, height: 0.092, lift: -0.004, coat: 0.034, stand: 20, density: 0.8 },
        { at: 2, width: 0.047, height: 0.066, coat: 0.028, stand: 20, density: 0.8 },
        { at: 2.6, width: 0.043, height: 0.053, lift: -0.002, coat: 0.022, stand: 20, density: 0.8 },
        { at: 3, width: 0.034, height: 0.036, lift: -0.008, coat: 0.018, stand: 20, density: 0.8 },
      ],
    },
    {
      name: "head", parent: "neck3", offset: { x: 0, y: 0.008, z: -0.02 }, blend: 0.03, lay: -1,
      bones: [
        { name: "head", reach: { x: 0, y: -0.125, z: 0.275 }, min: -40, max: 40, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.042, height: 0.04, lift: -0.006, coat: 0.012, stand: 10 },
        { at: 0.22, width: 0.058, height: 0.06, lift: -0.002, coat: 0.01, stand: 10 },
        { at: 0.42, width: 0.05, height: 0.054, lift: -0.004, coat: 0.008, stand: 10 },
        { at: 0.62, width: 0.036, height: 0.045, lift: -0.004, coat: 0.006, stand: 10 },
        { at: 0.84, width: 0.033, height: 0.039, lift: -0.003, coat: 0.004, stand: 10 },
        { at: 1, width: 0.03, height: 0.032, lift: -0.002, coat: 0.001, density: 0.2, stand: 10 },
      ],
      masses: [
        { at: 0.34, offset: { x: 0.04, y: 0.012, z: 0 }, radius: { x: 0.016, y: 0.016, z: 0.03 }, blend: 0.012 },
        { at: 0.34, offset: { x: -0.04, y: 0.012, z: 0 }, radius: { x: 0.016, y: 0.016, z: 0.03 }, blend: 0.012 },
        { at: 0.38, offset: { x: 0.054, y: 0.0055, z: 0 }, radius: { x: 0.0115, y: 0.011, z: 0.0165 }, blend: 0.006, kind: "hollow" },
        { at: 0.38, offset: { x: -0.054, y: 0.0055, z: 0 }, radius: { x: 0.0115, y: 0.011, z: 0.0165 }, blend: 0.006, kind: "hollow" },
        { at: 0.38, offset: { x: 0.0365, y: 0.005, z: 0 }, radius: { x: 0.02, y: 0.02, z: 0.02 }, part: "eye" },
        { at: 0.38, offset: { x: -0.0365, y: 0.005, z: 0 }, radius: { x: 0.02, y: 0.02, z: 0.02 }, part: "eye" },
        { at: 1, offset: { x: 0, y: 0.007, z: 0.013 }, radius: { x: 0.027, y: 0.0185, z: 0.0215 }, part: "nose" },
      ],
    },
    {
      name: "jaw", parent: "head", along: 0.3, offset: { x: 0, y: -0.042, z: 0 }, blend: 0.008, lay: -1,
      bones: [
        { name: "jaw", reach: { x: 0, y: -0.066, z: 0.182 }, max: 6, swing: 2 },
      ],
      sections: [
        { at: 0, width: 0.034, height: 0.026, coat: 0.008, stand: 10 },
        { at: 0.5, width: 0.024, height: 0.02, coat: 0.004, stand: 10 },
        { at: 1, width: 0.018, height: 0.014, coat: 0.002, stand: 10 },
      ],
    },
    {
      name: "ear", parent: "head", along: 0.07, offset: { x: 0.034, y: 0.03, z: 0 }, mirror: true, blend: 0.016, side: { x: -0.66, y: 0.73, z: 0 },
      bones: [
        { name: "ear", reach: { x: 0.14, y: 0.105, z: -0.03 }, min: -30, max: 30, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.02, height: 0.018, coat: 0.01, stand: 12 },
        { at: 0.35, width: 0.047, height: 0.016, coat: 0.008, stand: 12 },
        { at: 0.65, width: 0.042, height: 0.014, coat: 0.008, stand: 12 },
        { at: 0.9, width: 0.015, height: 0.01, coat: 0.006, stand: 12 },
        { at: 1, width: 0.008, height: 0.008, coat: 0.005, stand: 12 },
      ],
      masses: [
        { at: 0.5, offset: { x: 0, y: 0.015, z: 0 }, radius: { x: 0.033, y: 0.012, z: 0.062 }, blend: 0.008, kind: "hollow" },
      ],
    },
    {
      name: "tail", parent: "pelvis", along: 0, offset: { x: 0, y: 0.05, z: -0.055 }, side: { x: -1, y: 0, z: 0 }, blend: 0.03,
      bones: [
        { name: "tail1", reach: { x: 0, y: -0.05, z: -0.06 }, min: -90, max: 30, swing: 30 },
        { name: "tail2", reach: { x: 0, y: -0.08, z: -0.025 }, min: -60, max: 40, swing: 30 },
      ],
      sections: [
        { at: 0, width: 0.026, height: 0.024, coat: 0.022, stand: 35 },
        { at: 1, width: 0.024, height: 0.015, coat: 0.03, stand: 35 },
        { at: 2, width: 0.012, height: 0.009, coat: 0.03, stand: 35 },
      ],
    },
    {
      name: "foreleg", parent: "ribs", along: 0.86, offset: { x: 0.068, y: 0.05, z: 0 }, mirror: true, foot: true, blend: 0.08,
      bones: [
        { name: "scapula", reach: { x: 0.018, y: -0.2, z: 0.095 }, min: -20, max: 20, swing: 6 },
        { name: "humerus", reach: { x: 0.002, y: -0.135, z: -0.112 }, min: -45, max: 45, swing: 6 },
        { name: "radius", reach: { x: -0.006, y: -0.259, z: 0.012 }, min: -110, max: 30, swing: 4 },
        { name: "cannon", reach: { x: 0, y: -0.215, z: 0.004 }, min: -40, max: 95, swing: 4 },
        { name: "forefoot", reach: { x: 0, y: -0.085, z: 0.04 }, min: -80, max: 60, swing: 6 },
      ],
      sections: [
        { at: 0, width: 0.024, height: 0.06, coat: 0.022, stand: 12, density: 0.7 },
        { at: 0.6, width: 0.036, height: 0.08, coat: 0.022, stand: 12, density: 0.7 },
        { at: 1, width: 0.04, height: 0.07, coat: 0.02, stand: 12, density: 0.7 },
        { at: 1.5, width: 0.035, height: 0.059, coat: 0.016, stand: 12, density: 0.7 },
        { at: 2, width: 0.03, height: 0.048, coat: 0.012, stand: 8, density: 0.7 },
        { at: 2.4, width: 0.022, height: 0.031, coat: 0.01, stand: 8, density: 0.7 },
        { at: 2.85, width: 0.0165, height: 0.0205, coat: 0.008, stand: 8, density: 0.7 },
        { at: 3.05, width: 0.018, height: 0.022, coat: 0.008, stand: 8, density: 0.7 },
        { at: 3.4, width: 0.0145, height: 0.0175, coat: 0.007, stand: 8, density: 0.7 },
        { at: 3.85, width: 0.015, height: 0.018, coat: 0.007, stand: 8, density: 0.7 },
        { at: 4.1, width: 0.0175, height: 0.019, coat: 0.007, stand: 8, density: 0.7 },
        { at: 4.55, width: 0.0165, height: 0.016, coat: 0.006, stand: 8, density: 0.7 },
        { at: 5, width: 0.014, height: 0.012, coat: 0.003, stand: 8, density: 0.7 },
      ],
      masses: [
        { at: 1.4, offset: { x: 0, y: -0.054, z: 0 }, radius: { x: 0.028, y: 0.05, z: 0.076 }, blend: 0.055 },
        { at: 2, offset: { x: 0, y: -0.032, z: -0.01 }, radius: { x: 0.016, y: 0.022, z: 0.032 }, blend: 0.028 },
        { at: 4.86, offset: { x: 0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
        { at: 4.86, offset: { x: -0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
      ],
    },
    {
      name: "hindleg", parent: "pelvis", along: 0.18, offset: { x: 0.052, y: -0.0287, z: 0 }, mirror: true, foot: true, blend: 0.13,
      bones: [
        { name: "femur", reach: { x: 0.026, y: -0.205, z: 0.125 }, min: -55, max: 45, swing: 8 },
        { name: "tibia", reach: { x: -0.004, y: -0.235, z: -0.205 }, min: -50, max: 85, swing: 4 },
        { name: "metatarsus", reach: { x: 0, y: -0.29, z: 0.03 }, min: -95, max: 45, swing: 4 },
        { name: "hindfoot", reach: { x: 0, y: -0.085, z: 0.042 }, min: -80, max: 65, swing: 6 },
      ],
      sections: [
        { at: 0, width: 0.044, height: 0.09, coat: 0.022, stand: 12, density: 0.7 },
        { at: 0.45, width: 0.05, height: 0.106, lift: -0.014, coat: 0.022, stand: 12, density: 0.7 },
        { at: 0.78, width: 0.046, height: 0.086, lift: -0.004, coat: 0.018, stand: 12, density: 0.7 },
        { at: 1, width: 0.04, height: 0.064, lift: 0.004, coat: 0.016, stand: 12, density: 0.7 },
        { at: 1.4, width: 0.031, height: 0.048, lift: -0.004, coat: 0.012, stand: 8, density: 0.7 },
        { at: 1.85, width: 0.019, height: 0.0265, coat: 0.01, stand: 8, density: 0.7 },
        { at: 2.05, width: 0.0195, height: 0.029, lift: -0.002, coat: 0.009, stand: 8, density: 0.7 },
        { at: 2.35, width: 0.0155, height: 0.0205, coat: 0.008, stand: 8, density: 0.7 },
        { at: 2.85, width: 0.015, height: 0.0185, coat: 0.007, stand: 8, density: 0.7 },
        { at: 3.1, width: 0.018, height: 0.0195, coat: 0.007, stand: 8, density: 0.7 },
        { at: 3.55, width: 0.0165, height: 0.016, coat: 0.006, stand: 8, density: 0.7 },
        { at: 4, width: 0.014, height: 0.012, coat: 0.003, stand: 8, density: 0.7 },
      ],
      masses: [
        { at: 2, offset: { x: 0, y: -0.02, z: -0.012 }, radius: { x: 0.014, y: 0.02, z: 0.034 }, blend: 0.018 },
        { at: 3.86, offset: { x: 0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
        { at: 3.86, offset: { x: -0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
      ],
    },
    {
      name: "antler", parent: "head", along: 0.14, offset: { x: 0.024, y: 0.044, z: 0 }, mirror: true, part: "antler", curve: 1,
      bones: [
        { name: "beam1", reach: { x: 0.04, y: 0.075, z: -0.075 } },
        { name: "beam2", reach: { x: 0.066, y: 0.1, z: -0.04 } },
        { name: "beam3", reach: { x: 0.04, y: 0.11, z: 0.035 } },
        { name: "beam4", reach: { x: -0.004, y: 0.095, z: 0.075 } },
      ],
      sections: [
        { at: 0, width: 0.02, height: 0.02 },
        { at: 0.1, width: 0.0165, height: 0.0165 },
        { at: 0.3, width: 0.014, height: 0.014 },
        { at: 1.5, width: 0.0125, height: 0.0125 },
        { at: 3, width: 0.01, height: 0.01 },
        { at: 4, width: 0.0035, height: 0.0035 },
      ],
    },
    {
      name: "brow", parent: "beam1", along: 0.3, mirror: true, part: "antler", blend: 0.016, curve: 1,
      bones: [
        { name: "brow1", reach: { x: 0.006, y: 0.02, z: 0.05 } },
        { name: "brow2", reach: { x: 0.004, y: 0.05, z: 0.03 } },
      ],
      sections: [
        { at: 0, width: 0.0115, height: 0.0115 },
        { at: 1, width: 0.0085, height: 0.0085 },
        { at: 2, width: 0.003, height: 0.003 },
      ],
    },
    {
      name: "fork", parent: "beam2", along: 0.75, mirror: true, part: "antler", blend: 0.016, curve: 1,
      bones: [
        { name: "fork1", reach: { x: -0.01, y: 0.055, z: 0.045 } },
        { name: "fork2", reach: { x: -0.012, y: 0.075, z: 0.012 } },
      ],
      sections: [
        { at: 0, width: 0.011, height: 0.011 },
        { at: 1, width: 0.0085, height: 0.0085 },
        { at: 2, width: 0.003, height: 0.003 },
      ],
    },
  ],
};
