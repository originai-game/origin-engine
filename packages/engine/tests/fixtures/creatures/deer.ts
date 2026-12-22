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
        { at: 0, width: 0.075, height: 0.085, lift: -0.02, coat: 0.022 },
        { at: 0.4, width: 0.108, height: 0.122, lift: -0.012, coat: 0.022 },
        { at: 1, width: 0.105, height: 0.118, lift: -0.008, coat: 0.02 },
        { at: 1.6, width: 0.112, height: 0.13, lift: -0.016, coat: 0.02 },
        { at: 2.5, width: 0.124, height: 0.165, lift: -0.036, coat: 0.022 },
        { at: 3.1, width: 0.115, height: 0.168, lift: -0.04, coat: 0.024 },
        { at: 3.55, width: 0.09, height: 0.13, lift: -0.012, coat: 0.028 },
        { at: 4, width: 0.052, height: 0.066, lift: 0.03, coat: 0.03 },
      ],
    },
    {
      name: "neck", parent: "chest", along: 0.55, offset: { x: 0, y: 0.045, z: 0 }, blend: 0.085, lay: -1,
      bones: [
        { name: "neck1", reach: { x: 0, y: 0.155, z: 0.12 }, min: -30, max: 30, swing: 25 },
        { name: "neck2", reach: { x: 0, y: 0.17, z: 0.085 }, min: -30, max: 30, swing: 25 },
        { name: "neck3", reach: { x: 0, y: 0.11, z: 0.04 }, min: -30, max: 30, swing: 25 },
      ],
      sections: [
        { at: 0, width: 0.078, height: 0.125, coat: 0.032 },
        { at: 1, width: 0.058, height: 0.086, coat: 0.034 },
        { at: 2, width: 0.046, height: 0.062, coat: 0.028 },
        { at: 2.6, width: 0.043, height: 0.052, lift: -0.002, coat: 0.022 },
        { at: 3, width: 0.034, height: 0.036, lift: -0.008, coat: 0.018 },
      ],
    },
    {
      name: "head", parent: "neck3", offset: { x: 0, y: 0.008, z: -0.02 }, blend: 0.03, lay: -1,
      bones: [
        { name: "head", reach: { x: 0, y: -0.125, z: 0.275 }, min: -40, max: 40, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.042, height: 0.04, lift: -0.006, coat: 0.012 },
        { at: 0.22, width: 0.058, height: 0.06, lift: -0.002, coat: 0.01 },
        { at: 0.42, width: 0.05, height: 0.054, lift: -0.004, coat: 0.008 },
        { at: 0.62, width: 0.034, height: 0.04, lift: -0.004, coat: 0.006 },
        { at: 0.84, width: 0.03, height: 0.033, lift: -0.003, coat: 0.004 },
        { at: 1, width: 0.026, height: 0.025, lift: -0.002, coat: 0.001, density: 0.2 },
      ],
      masses: [
        { at: 0.34, offset: { x: 0.04, y: 0.012, z: 0 }, radius: { x: 0.016, y: 0.016, z: 0.03 }, blend: 0.012 },
        { at: 0.34, offset: { x: -0.04, y: 0.012, z: 0 }, radius: { x: 0.016, y: 0.016, z: 0.03 }, blend: 0.012 },
        { at: 0.38, offset: { x: 0.053, y: 0.006, z: 0 }, radius: { x: 0.012, y: 0.013, z: 0.018 }, blend: 0.006, kind: "hollow" },
        { at: 0.38, offset: { x: -0.053, y: 0.006, z: 0 }, radius: { x: 0.012, y: 0.013, z: 0.018 }, blend: 0.006, kind: "hollow" },
        { at: 0.38, offset: { x: 0.0455, y: 0.005, z: 0 }, radius: { x: 0.0145, y: 0.0145, z: 0.0145 }, part: "eye" },
        { at: 0.38, offset: { x: -0.0455, y: 0.005, z: 0 }, radius: { x: 0.0145, y: 0.0145, z: 0.0145 }, part: "eye" },
        { at: 1, offset: { x: 0, y: 0.004, z: 0.014 }, radius: { x: 0.022, y: 0.017, z: 0.016 }, part: "nose" },
      ],
    },
    {
      name: "jaw", parent: "head", along: 0.3, offset: { x: 0, y: -0.042, z: 0 }, blend: 0.008, lay: -1,
      bones: [
        { name: "jaw", reach: { x: 0, y: -0.066, z: 0.182 }, max: 6, swing: 2 },
      ],
      sections: [
        { at: 0, width: 0.034, height: 0.026, coat: 0.008 },
        { at: 0.5, width: 0.02, height: 0.016, coat: 0.004 },
        { at: 1, width: 0.013, height: 0.01, coat: 0.002 },
      ],
    },
    {
      name: "ear", parent: "head", along: 0.07, offset: { x: 0.034, y: 0.03, z: 0 }, mirror: true, blend: 0.016, side: { x: -0.66, y: 0.73, z: 0 },
      bones: [
        { name: "ear", reach: { x: 0.105, y: 0.085, z: -0.03 }, min: -30, max: 30, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.02, height: 0.018, coat: 0.01 },
        { at: 0.35, width: 0.04, height: 0.015, coat: 0.008 },
        { at: 0.65, width: 0.034, height: 0.013, coat: 0.008 },
        { at: 0.9, width: 0.015, height: 0.01, coat: 0.006 },
        { at: 1, width: 0.008, height: 0.008, coat: 0.005 },
      ],
      masses: [
        { at: 0.5, offset: { x: 0, y: 0.015, z: 0 }, radius: { x: 0.025, y: 0.011, z: 0.046 }, blend: 0.008, kind: "hollow" },
      ],
    },
    {
      name: "tail", parent: "pelvis", along: 0, offset: { x: 0, y: 0.05, z: -0.055 }, side: { x: -1, y: 0, z: 0 }, blend: 0.03,
      bones: [
        { name: "tail1", reach: { x: 0, y: -0.05, z: -0.06 }, min: -90, max: 30, swing: 30 },
        { name: "tail2", reach: { x: 0, y: -0.08, z: -0.025 }, min: -60, max: 40, swing: 30 },
      ],
      sections: [
        { at: 0, width: 0.026, height: 0.024, coat: 0.03 },
        { at: 1, width: 0.026, height: 0.016, coat: 0.05 },
        { at: 2, width: 0.014, height: 0.01, coat: 0.035 },
      ],
    },
    {
      name: "foreleg", parent: "chest", along: 0.1, offset: { x: 0.07, y: 0.052, z: 0 }, mirror: true, foot: true, blend: 0.05,
      bones: [
        { name: "scapula", reach: { x: 0.02, y: -0.2, z: 0.105 }, min: -20, max: 20, swing: 6 },
        { name: "humerus", reach: { x: 0, y: -0.15, z: -0.105 }, min: -45, max: 45, swing: 6 },
        { name: "radius", reach: { x: -0.01, y: -0.245, z: 0.01 }, min: -110, max: 30, swing: 4 },
        { name: "cannon", reach: { x: 0, y: -0.215, z: 0.004 }, min: -40, max: 95, swing: 4 },
        { name: "forefoot", reach: { x: 0, y: -0.085, z: 0.04 }, min: -50, max: 60, swing: 6 },
      ],
      sections: [
        { at: 0, width: 0.034, height: 0.078, coat: 0.022 },
        { at: 0.6, width: 0.046, height: 0.096, coat: 0.022 },
        { at: 1, width: 0.05, height: 0.082, coat: 0.02 },
        { at: 1.5, width: 0.04, height: 0.066, coat: 0.016 },
        { at: 2, width: 0.03, height: 0.047, coat: 0.012 },
        { at: 2.4, width: 0.022, height: 0.031, coat: 0.01 },
        { at: 2.85, width: 0.0165, height: 0.0205, coat: 0.008 },
        { at: 3.05, width: 0.018, height: 0.022, coat: 0.008 },
        { at: 3.4, width: 0.0145, height: 0.0175, coat: 0.007 },
        { at: 3.85, width: 0.015, height: 0.018, coat: 0.007 },
        { at: 4.1, width: 0.0175, height: 0.019, coat: 0.007 },
        { at: 4.55, width: 0.0165, height: 0.016, coat: 0.006 },
        { at: 5, width: 0.014, height: 0.012, coat: 0.003 },
      ],
      masses: [
        { at: 2, offset: { x: 0, y: -0.036, z: -0.01 }, radius: { x: 0.016, y: 0.024, z: 0.032 }, blend: 0.024 },
        { at: 4.86, offset: { x: 0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
        { at: 4.86, offset: { x: -0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
      ],
    },
    {
      name: "hindleg", parent: "pelvis", along: 0.18, offset: { x: 0.062, y: -0.0207, z: 0 }, mirror: true, foot: true, blend: 0.06,
      bones: [
        { name: "femur", reach: { x: 0.018, y: -0.215, z: 0.125 }, min: -55, max: 45, swing: 8 },
        { name: "tibia", reach: { x: -0.004, y: -0.235, z: -0.2 }, min: -50, max: 85, swing: 4 },
        { name: "metatarsus", reach: { x: 0, y: -0.29, z: 0.03 }, min: -95, max: 45, swing: 4 },
        { name: "hindfoot", reach: { x: 0, y: -0.085, z: 0.042 }, min: -50, max: 65, swing: 6 },
      ],
      sections: [
        { at: 0, width: 0.062, height: 0.108, coat: 0.022 },
        { at: 0.45, width: 0.066, height: 0.114, lift: -0.01, coat: 0.022 },
        { at: 0.78, width: 0.054, height: 0.086, lift: 0.004, coat: 0.018 },
        { at: 1, width: 0.044, height: 0.064, lift: 0.006, coat: 0.016 },
        { at: 1.4, width: 0.033, height: 0.048, lift: -0.004, coat: 0.012 },
        { at: 1.85, width: 0.019, height: 0.0265, coat: 0.01 },
        { at: 2.05, width: 0.0195, height: 0.029, lift: -0.002, coat: 0.009 },
        { at: 2.35, width: 0.0155, height: 0.0205, coat: 0.008 },
        { at: 2.85, width: 0.015, height: 0.0185, coat: 0.007 },
        { at: 3.1, width: 0.018, height: 0.0195, coat: 0.007 },
        { at: 3.55, width: 0.0165, height: 0.016, coat: 0.006 },
        { at: 4, width: 0.014, height: 0.012, coat: 0.003 },
      ],
      masses: [
        { at: 2, offset: { x: 0, y: -0.02, z: -0.012 }, radius: { x: 0.014, y: 0.02, z: 0.034 }, blend: 0.018 },
        { at: 1.02, offset: { x: 0, y: 0.03, z: 0 }, radius: { x: 0.026, y: 0.03, z: 0.04 }, blend: 0.03 },
        { at: 3.86, offset: { x: 0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
        { at: 3.86, offset: { x: -0.0125, y: -0.006, z: 0.004 }, radius: { x: 0.0135, y: 0.022, z: 0.036 }, part: "hoof" },
      ],
    },
    {
      name: "antler", parent: "head", along: 0.14, offset: { x: 0.024, y: 0.048, z: 0 }, mirror: true, part: "antler",
      bones: [
        { name: "beam1", reach: { x: 0.05, y: 0.11, z: -0.085 } },
        { name: "beam2", reach: { x: 0.075, y: 0.13, z: -0.01 } },
        { name: "beam3", reach: { x: 0.015, y: 0.135, z: 0.085 } },
      ],
      sections: [
        { at: 0, width: 0.019, height: 0.019 },
        { at: 0.12, width: 0.0145, height: 0.0145 },
        { at: 1, width: 0.0125, height: 0.0125 },
        { at: 2, width: 0.011, height: 0.011 },
        { at: 3, width: 0.005, height: 0.005 },
      ],
    },
    {
      name: "brow", parent: "beam1", along: 0.18, mirror: true, part: "antler", blend: 0.01,
      bones: [
        { name: "brow", reach: { x: 0.01, y: 0.07, z: 0.075 } },
      ],
      sections: [
        { at: 0, width: 0.011, height: 0.011 },
        { at: 1, width: 0.0048, height: 0.0048 },
      ],
    },
    {
      name: "fork", parent: "beam2", along: 0.45, mirror: true, part: "antler", blend: 0.01,
      bones: [
        { name: "fork", reach: { x: -0.01, y: 0.11, z: 0.055 } },
      ],
      sections: [
        { at: 0, width: 0.0105, height: 0.0105 },
        { at: 1, width: 0.0048, height: 0.0048 },
      ],
    },
  ],
};
