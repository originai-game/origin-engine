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
        { at: 0, width: 0.028, height: 0.032, lift: -0.008, coat: 0.03 },
        { at: 0.35, width: 0.042, height: 0.046, lift: -0.007, coat: 0.03 },
        { at: 1, width: 0.044, height: 0.049, lift: -0.004, coat: 0.028 },
        { at: 1.6, width: 0.044, height: 0.052, lift: -0.006, coat: 0.026 },
        { at: 2.4, width: 0.051, height: 0.066, lift: -0.014, coat: 0.026 },
        { at: 3.1, width: 0.051, height: 0.072, lift: -0.017, coat: 0.028 },
        { at: 3.6, width: 0.043, height: 0.06, lift: -0.01, coat: 0.034 },
        { at: 4, width: 0.03, height: 0.038, lift: 0.002, coat: 0.04 },
      ],
    },
    {
      name: "neck", parent: "chest", along: 0.62, offset: { x: 0, y: 0.018, z: 0 }, blend: 0.035, lay: -1,
      bones: [
        { name: "neck1", reach: { x: 0, y: 0.036, z: 0.052 }, min: -35, max: 35, swing: 30 },
        { name: "neck2", reach: { x: 0, y: 0.04, z: 0.036 }, min: -35, max: 35, swing: 30 },
      ],
      sections: [
        { at: 0, width: 0.04, height: 0.052, coat: 0.036 },
        { at: 1, width: 0.034, height: 0.041, coat: 0.036 },
        { at: 1.6, width: 0.031, height: 0.034, lift: -0.002, coat: 0.03 },
        { at: 2, width: 0.024, height: 0.024, lift: -0.004, coat: 0.026 },
      ],
    },
    {
      name: "head", parent: "neck2", offset: { x: 0, y: 0.004, z: -0.006 }, blend: 0.018, lay: -1,
      bones: [
        { name: "head", reach: { x: 0, y: -0.03, z: 0.136 }, min: -40, max: 40, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.028, height: 0.026, lift: -0.004, coat: 0.018 },
        { at: 0.2, width: 0.038, height: 0.033, lift: -0.001, coat: 0.015 },
        { at: 0.38, width: 0.036, height: 0.031, lift: -0.001, coat: 0.008 },
        { at: 0.53, width: 0.0235, height: 0.0225, lift: -0.005, coat: 0.007 },
        { at: 0.72, width: 0.0155, height: 0.015, lift: -0.006, coat: 0.004 },
        { at: 0.92, width: 0.0115, height: 0.011, lift: -0.004, coat: 0.002 },
        { at: 1, width: 0.008, height: 0.008, lift: -0.003, density: 0 },
      ],
      masses: [
        { at: 0.3, offset: { x: 0.026, y: -0.012, z: 0 }, radius: { x: 0.016, y: 0.017, z: 0.028 }, blend: 0.014 },
        { at: 0.3, offset: { x: -0.026, y: -0.012, z: 0 }, radius: { x: 0.016, y: 0.017, z: 0.028 }, blend: 0.014 },
        { at: 0.47, offset: { x: 0.0175, y: 0.0125, z: 0 }, radius: { x: 0.007, y: 0.0055, z: 0.0085 }, blend: 0.004, kind: "hollow" },
        { at: 0.47, offset: { x: -0.0175, y: 0.0125, z: 0 }, radius: { x: 0.007, y: 0.0055, z: 0.0085 }, blend: 0.004, kind: "hollow" },
        { at: 0.47, offset: { x: 0.0165, y: 0.0105, z: 0 }, radius: { x: 0.0066, y: 0.0066, z: 0.0066 }, part: "eye" },
        { at: 0.47, offset: { x: -0.0165, y: 0.0105, z: 0 }, radius: { x: 0.0066, y: 0.0066, z: 0.0066 }, part: "eye" },
        { at: 1, offset: { x: 0, y: 0.003, z: 0.0035 }, radius: { x: 0.0075, y: 0.0062, z: 0.0062 }, part: "nose" },
      ],
    },
    {
      name: "jaw", parent: "head", along: 0.38, offset: { x: 0, y: -0.0165, z: 0 }, blend: 0.004, lay: -1,
      bones: [
        { name: "jaw", reach: { x: 0, y: -0.014, z: 0.072 }, max: 6, swing: 2 },
      ],
      sections: [
        { at: 0, width: 0.018, height: 0.01, coat: 0.008 },
        { at: 0.5, width: 0.0105, height: 0.0065, coat: 0.003 },
        { at: 1, width: 0.0065, height: 0.0045, coat: 0.001 },
      ],
    },
    {
      name: "ear", parent: "head", along: 0.13, offset: { x: 0.021, y: 0.022, z: 0 }, mirror: true, blend: 0.01, side: { x: 0.85, y: -0.25, z: -0.42 },
      bones: [
        { name: "ear", reach: { x: 0.02, y: 0.074, z: -0.006 }, min: -30, max: 30, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.021, height: 0.014, coat: 0.012 },
        { at: 0.3, width: 0.0245, height: 0.0095, coat: 0.008 },
        { at: 0.65, width: 0.017, height: 0.0072, coat: 0.006 },
        { at: 0.9, width: 0.0075, height: 0.0052, coat: 0.004 },
        { at: 1, width: 0.004, height: 0.004, coat: 0.003 },
      ],
      masses: [
        { at: 0.42, offset: { x: 0, y: -0.0095, z: 0 }, radius: { x: 0.0155, y: 0.008, z: 0.029 }, blend: 0.005, kind: "hollow" },
      ],
    },
    {
      name: "tail", parent: "pelvis", along: 0, offset: { x: 0, y: 0.018, z: 0.012 }, side: { x: -1, y: 0, z: 0 }, blend: 0.016,
      bones: [
        { name: "tail1", reach: { x: 0, y: -0.016, z: -0.062 }, min: -50, max: 50, swing: 40 },
        { name: "tail2", reach: { x: 0, y: -0.04, z: -0.058 }, min: -40, max: 40, swing: 40 },
        { name: "tail3", reach: { x: 0, y: -0.046, z: -0.056 }, min: -40, max: 40, swing: 40 },
        { name: "tail4", reach: { x: 0, y: -0.036, z: -0.064 }, min: -40, max: 40, swing: 40 },
        { name: "tail5", reach: { x: 0, y: -0.018, z: -0.068 }, min: -40, max: 40, swing: 40 },
      ],
      sections: [
        { at: 0, width: 0.016, height: 0.016, coat: 0.026 },
        { at: 0.6, width: 0.012, height: 0.012, coat: 0.04 },
        { at: 1.6, width: 0.01, height: 0.01, coat: 0.056 },
        { at: 3, width: 0.008, height: 0.008, coat: 0.066 },
        { at: 4.2, width: 0.006, height: 0.006, coat: 0.058 },
        { at: 5, width: 0.004, height: 0.004, coat: 0.022 },
      ],
    },
    {
      name: "foreleg", parent: "chest", along: 0.1, offset: { x: 0.03, y: 0.034, z: 0 }, mirror: true, foot: true, blend: 0.022,
      bones: [
        { name: "scapula", reach: { x: 0.008, y: -0.084, z: 0.046 }, min: -25, max: 25, swing: 8 },
        { name: "humerus", reach: { x: 0.003, y: -0.076, z: -0.05 }, min: -45, max: 50, swing: 8 },
        { name: "radius", reach: { x: -0.004, y: -0.112, z: 0.008 }, min: -100, max: 40, swing: 5 },
        { name: "metacarpus", reach: { x: 0, y: -0.036, z: 0.008 }, min: -40, max: 90, swing: 8 },
        { name: "forepaw", reach: { x: 0, y: -0.008, z: 0.03 }, min: -50, max: 60, swing: 8 },
      ],
      sections: [
        { at: 0, width: 0.014, height: 0.034, coat: 0.026 },
        { at: 0.6, width: 0.02, height: 0.04, coat: 0.024 },
        { at: 1, width: 0.022, height: 0.034, coat: 0.022 },
        { at: 1.5, width: 0.019, height: 0.029, coat: 0.018 },
        { at: 2, width: 0.0135, height: 0.021, coat: 0.012 },
        { at: 2.35, width: 0.0115, height: 0.0165, coat: 0.009 },
        { at: 3, width: 0.0085, height: 0.0095, coat: 0.007 },
        { at: 3.5, width: 0.0085, height: 0.0088, coat: 0.006 },
        { at: 4, width: 0.0105, height: 0.0095, coat: 0.006 },
        { at: 4.5, width: 0.0125, height: 0.0085, coat: 0.005 },
        { at: 5, width: 0.008, height: 0.005, coat: 0.003 },
      ],
      masses: [
        { at: 2, offset: { x: 0, y: -0.016, z: -0.004 }, radius: { x: 0.007, y: 0.01, z: 0.013 }, blend: 0.01 },
        { at: 4.75, offset: { x: 0.0112, y: -0.001, z: 0.002 }, radius: { x: 0.0052, y: 0.0066, z: 0.0115 }, blend: 0.0015 },
        { at: 4.75, offset: { x: -0.0112, y: -0.001, z: 0.002 }, radius: { x: 0.0052, y: 0.0066, z: 0.0115 }, blend: 0.0015 },
        { at: 4.85, offset: { x: 0.0042, y: -0.0005, z: 0.007 }, radius: { x: 0.005, y: 0.0068, z: 0.012 }, blend: 0.0015 },
        { at: 4.85, offset: { x: -0.0042, y: -0.0005, z: 0.007 }, radius: { x: 0.005, y: 0.0068, z: 0.012 }, blend: 0.0015 },
      ],
    },
    {
      name: "hindleg", parent: "pelvis", along: 0.18, offset: { x: 0.026, y: -0.006, z: 0 }, mirror: true, foot: true, blend: 0.026,
      bones: [
        { name: "femur", reach: { x: 0.008, y: -0.09, z: 0.048 }, min: -60, max: 50, swing: 10 },
        { name: "tibia", reach: { x: 0, y: -0.092, z: -0.078 }, min: -50, max: 90, swing: 5 },
        { name: "metatarsus", reach: { x: 0, y: -0.084, z: 0.012 }, min: -90, max: 50, swing: 5 },
        { name: "hindpaw", reach: { x: 0, y: -0.008, z: 0.036 }, min: -50, max: 70, swing: 8 },
      ],
      sections: [
        { at: 0, width: 0.026, height: 0.046, coat: 0.028 },
        { at: 0.45, width: 0.028, height: 0.048, lift: -0.004, coat: 0.026 },
        { at: 0.78, width: 0.0225, height: 0.036, lift: 0.002, coat: 0.022 },
        { at: 1, width: 0.0185, height: 0.027, lift: 0.002, coat: 0.018 },
        { at: 1.4, width: 0.0155, height: 0.0225, lift: -0.002, coat: 0.013 },
        { at: 1.85, width: 0.009, height: 0.0115, coat: 0.008 },
        { at: 2.05, width: 0.009, height: 0.0125, lift: -0.001, coat: 0.007 },
        { at: 2.5, width: 0.008, height: 0.0095, coat: 0.006 },
        { at: 3, width: 0.01, height: 0.0095, coat: 0.006 },
        { at: 3.5, width: 0.012, height: 0.0085, coat: 0.005 },
        { at: 4, width: 0.008, height: 0.005, coat: 0.003 },
      ],
      masses: [
        { at: 2, offset: { x: 0, y: -0.0085, z: -0.004 }, radius: { x: 0.006, y: 0.0085, z: 0.013 }, blend: 0.008 },
        { at: 1.02, offset: { x: 0, y: 0.012, z: 0 }, radius: { x: 0.011, y: 0.013, z: 0.016 }, blend: 0.012 },
        { at: 3.72, offset: { x: 0.0108, y: -0.001, z: 0.002 }, radius: { x: 0.005, y: 0.0064, z: 0.0115 }, blend: 0.0015 },
        { at: 3.72, offset: { x: -0.0108, y: -0.001, z: 0.002 }, radius: { x: 0.005, y: 0.0064, z: 0.0115 }, blend: 0.0015 },
        { at: 3.82, offset: { x: 0.004, y: -0.0005, z: 0.007 }, radius: { x: 0.0048, y: 0.0066, z: 0.012 }, blend: 0.0015 },
        { at: 3.82, offset: { x: -0.004, y: -0.0005, z: 0.007 }, radius: { x: 0.0048, y: 0.0066, z: 0.012 }, blend: 0.0015 },
      ],
    },
  ],
};
