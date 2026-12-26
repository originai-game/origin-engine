import type { CreatureBlade, CreatureBlades, CreatureDesc, CreatureLimb, CreatureMark, CreatureScales, CreatureTone } from "@origingame/engine";

type V = { x: number; y: number; z: number };
const rgb = (r: number, g: number, b: number) => ({ r, g, b });
const both = [1, -1];

/** What one kind of bird differs from another by, in metres and degrees. */
export interface Bird {
  /** Everything's size over a pigeon's, whose measures the others are in. */
  size: number;
  /** How far the trunk is pitched up as it stands. */
  pitch: number;
  /** The trunk's girth, the neck's length and girth and the head's size over a pigeon's. */
  girth: number; neck: number; throat: number; head: number;
  /** A leg's bones, thigh first, and how thick its shank is. */
  leg: [number, number, number, number]; shank: number;
  bill: { length: number; depth: number; hook: number; color: ReturnType<typeof rgb>; cere: number };
  /** The wing's upper arm, forearm and hand, and how high up the side it hangs; its feathers' lengths and counts, inner, mid and outer. */
  arm: [number, number, number]; hang: number; feathers: { inner: number; outer: number; tip: number; width: number; secondaries: number; primaries: number };
  tail: { length: number; count: number; width: number; notch: number };
  iris: ReturnType<typeof rgb>; eye: number;
  /** The skin round its eye. */
  lid: ReturnType<typeof rgb>;
  /** Its plumage from the root of its tail to its head, its legs' skin, and what lies over them. */
  tones: CreatureTone[]; marks: CreatureMark[]; skin: ReturnType<typeof rgb>;
  /** Flight feathers, coverts and tail, from their roots. */
  flight: CreatureTone[]; inner: CreatureTone[]; covert: CreatureTone[]; tailTones: CreatureTone[];
  innerMarks: CreatureMark[]; covertMarks: CreatureMark[]; edge: ReturnType<typeof rgb>; margin: number;
}

/** A bird standing with its wings spread, for og.Stroke to beat and og.Fan to fold. */
export function bird(b: Bird): CreatureDesc {
  const s = b.size, a = b.pitch * Math.PI / 180, [cos, sin] = [Math.cos(a), Math.sin(a)];
  // A direction of the level bird as the pitched trunk carries it.
  const on = (x: number, y: number, z: number): V => ({ x: x * s, y: (y * cos + z * sin) * s, z: (z * cos - y * sin) * s });
  const up = (x: number, y: number, z: number): V => ({ x: x * s, y: y * s, z: z * s });
  const across = { x: 1, y: 0, z: 0 }, g = b.girth * s, h = b.head * s, t = b.throat * s, n = b.neck;
  const vane = { shaft: { color: rgb(0.05, 0.045, 0.04), width: 0.0008 * s }, barbs: 0.0005 * s, barbAngle: 38, barbRelief: 0.00005 * s, fray: 0.14, thick: 0.0013 * s };
  const feather = (row: Partial<CreatureBlades> & { blades: CreatureBlade[] }): CreatureBlades => ({ part: "feather", web: 0, ...vane, ...row });
  // A small feather's shaft hardly shows.
  const small = { shaft: { color: rgb(b.covert[0]!.color!.r * 0.6, b.covert[0]!.color!.g * 0.6, b.covert[0]!.color!.b * 0.6), width: 0.0005 * s } };
  // Only the great coverts are pale at their edges.
  const fringe = { margin: { color: b.edge, width: b.margin * s }, marginStrength: 0.55 };
  const f = b.feathers, tl = b.tail, plumage = (rows: number, from: number, to: number, aspect = 0.75): CreatureScales => ({ from, to, rows, aspect, relief: 0.00022 * s, rim: 0.14, glint: 0.3, fray: 0.7 });
  const toe = (name: string, x: number, z: number, long: number): CreatureLimb => ({
    name, parent: "toe", along: 0.02, mirror: true, offset: up(0, -0.0004, 0), blend: 0.001 * s, tipEnd: 0.006 * s, part: "foot",
    bones: [{ name, reach: up(x * long, -0.0012, z * long), hinge: across, min: -40, max: 40 }],
    sections: [{ at: 0, width: b.shank * 0.9 * s, height: b.shank * 0.9 * s }, { at: 0.55, width: b.shank * 0.82 * s, height: b.shank * 0.85 * s }, { at: 0.86, width: b.shank * 0.7 * s, height: b.shank * 0.74 * s }, { at: 1, width: b.shank * 0.5 * s, height: b.shank * 0.58 * s }],
    tones: shankTones(0.84, 0.92), scales: [{ from: 0, to: 0.86, rows: 9, aspect: 0.8, relief: 0.0002 * s, rim: 0.4 }],
  });
  const claw = rgb(0.02, 0.018, 0.016);
  const shankTones = (skin: number, nail: number): CreatureTone[] => [{ at: skin, color: b.skin, roughness: 0.5 }, { at: nail, color: claw, roughness: 0.3 }];
  return {
    seed: 1, cell: 0.0018 * s,
    limbs: [
      {
        name: "trunk", curve: 1, lay: -1, rootEnd: 0.02 * s,
        bones: [
          { name: "pelvis", reach: on(0, 0, 0.06), hinge: across, min: -10, max: 10, swing: 5 },
          { name: "chest", reach: on(0, 0.004, 0.066), hinge: across, min: -10, max: 10, swing: 5 },
          { name: "neck1", reach: on(0, 0.013 * n, 0.02 * n), hinge: across, min: -40, max: 40, swing: 40 },
          { name: "neck2", reach: up(0, 0.025 * n, 0.009 * n), hinge: across, min: -45, max: 45, swing: 45 },
          { name: "neck3", reach: up(0, 0.022 * n, 0.004 * n), hinge: across, min: -45, max: 45, swing: 45 },
          { name: "skull", reach: up(0, 0.002 * b.head, 0.018 * b.head), hinge: across, min: -50, max: 50, swing: 50 },
        ],
        tipEnd: 0.0062 * h,
        sections: [
          { at: 0, width: 0.024 * g, height: 0.0185 * g, lift: 0.001 * g },
          { at: 0.4, width: 0.037 * g, height: 0.032 * g, lift: -0.005 * g },
          { at: 1, width: 0.0465 * g, height: 0.0455 * g, lift: -0.01 * g },
          { at: 1.5, width: 0.0475 * g, height: 0.049 * g, lift: -0.0095 * g },
          { at: 2, width: 0.041 * g, height: 0.0435 * g, lift: -0.005 * g },
          { at: 2.6, width: (0.041 * g + 0.0238 * t) / 2, height: (0.0435 * g + 0.0255 * t) / 2, lift: -0.0012 * g },
          { at: 3.2, width: 0.0238 * t, height: 0.0255 * t },
          { at: 4, width: 0.0178 * t, height: 0.0195 * t },
          { at: 4.7, width: 0.0158 * h, height: 0.0172 * h, lift: 0.0002 * h },
          { at: 5.35, width: 0.0154 * h, height: 0.0178 * h, lift: 0.0014 * h },
          { at: 6, width: 0.0112 * h, height: 0.0132 * h, lift: 0.0014 * h },
        ],
        // The throat runs up to the chin.
        masses: [{ at: 4.72, offset: { x: 0, y: -0.0125 * h, z: 0.004 * h }, radius: { x: 0.0132 * h, y: 0.0145 * h, z: (0.026 - 0.009 * n) * h }, blend: 0.005 * h }, { at: 3, offset: { x: 0, y: 0, z: (1 - n) * 0.024 * t }, radius: { x: 0.017 * t, y: 0.013 * t, z: 0.0225 * t }, blend: 0.008 * t }, ...both.flatMap(k => [
          { at: 5.45, offset: { x: k * 0.0168 * h, y: 0.0024 * h, z: 0.0005 * h }, radius: { x: 0.0032 * h, y: 0.0041 * h * b.eye, z: 0.0042 * h * b.eye }, blend: 0.0012 * h, kind: "hollow" as const, rings: [{ color: b.lid, roughness: 0.6 }] },
          { at: 5.45, offset: { x: k * 0.0121 * h, y: 0.0024 * h, z: 0.0005 * h }, radius: { x: 0.0036 * h, y: 0.0038 * h * b.eye, z: 0.0038 * h * b.eye }, part: "eye", facing: { x: k, y: 0.05, z: 0.1 }, rings: [
            { around: 34, color: rgb(0.003, 0.003, 0.003), roughness: 0.05 }, { around: 62, color: b.iris, roughness: 0.2 }, { around: 180, color: rgb(0.06, 0.05, 0.05), roughness: 0.4 },
          ] },
        ])],
        tones: b.tones, marks: b.marks,
        // Smaller and closer from the breast to the face.
        // Shoulder feathers from the mantle over the roots of the wings.
        blades: both.flatMap(k => [66, 50, 34].map((round, i) => feather({ count: 9 - i, ...small, tones: b.covert, blades: [
          { at: 1.2 + 0.1 * i, around: k * round, length: 0.05 * g, width: 0.02 * g, sweep: -86, bow: -14, roll: -90, cup: 50 }, { at: 1.98, around: k * (round - 6), length: 0.036 * g, width: 0.017 * g, sweep: -84, bow: -14, roll: -90, cup: 50 },
        ] }))),
        scales: [plumage(56, 0, 3.2, 0.9), { ...plumage(72, 2.4, 6, 1.1), relief: 0.00014 * s, glint: 0.2, rim: 0.1 }],
      },
      {
        name: "bill", parent: "skull", along: 0.95, offset: up(0, -0.0006, 0), part: "bill", tipEnd: b.bill.length * 0.45 * s,
        bones: [{ name: "bill", reach: up(0, -0.0024 - b.bill.hook, b.bill.length * 0.85), hinge: across, min: -5, max: 5 }],
        sections: [{ at: 0, width: b.bill.depth * 0.95 * s, height: b.bill.depth * s }, { at: 0.55, width: b.bill.depth * 0.66 * s, height: b.bill.depth * 0.68 * s }, { at: 1, width: b.bill.depth * 0.42 * s, height: b.bill.depth * 0.5 * s }],
        tones: [{ at: 0, color: b.bill.color, roughness: 0.4 }],
        marks: [{ from: 0.4, to: 0.6, above: 50, below: 66, size: { x: 0.0018 * s, y: 0.0005 * s }, color: rgb(0.004, 0.004, 0.004), relief: -0.0004 * s }],
        masses: b.bill.cere > 0 ? both.map(k => ({ at: 0.52, offset: { x: k * 0.0016 * s, y: b.bill.depth * 0.66 * s, z: 0 }, radius: { x: 0.0025 * b.bill.cere * s, y: 0.002 * b.bill.cere * s, z: 0.0042 * b.bill.cere * s }, part: "cere", rings: [{ around: 180, color: rgb(0.62, 0.6, 0.58), roughness: 0.75 }] })) : [],
      },
      {
        name: "jaw", parent: "skull", along: 0.9, offset: up(0, -0.0006 - b.bill.depth * 0.95, 0), part: "bill", tipEnd: b.bill.length * 0.3 * s,
        bones: [{ name: "jaw", reach: up(0, -0.0002 - b.bill.hook * 0.4, b.bill.length * 0.85), hinge: across, min: 0, max: 30 }],
        sections: [{ at: 0, width: b.bill.depth * 0.88 * s, height: b.bill.depth * 0.56 * s }, { at: 0.6, width: b.bill.depth * 0.6 * s, height: b.bill.depth * 0.36 * s }, { at: 1, width: b.bill.depth * 0.38 * s, height: b.bill.depth * 0.24 * s }],
        tones: [{ at: 0, color: b.bill.color, roughness: 0.45 }],
      },
      {
        // Its thigh is in the plumage; past the heel it is bare, down to its middle toe.
        name: "leg", parent: "pelvis", along: 0.85, offset: on(0.0235 * b.girth, -0.018 * b.girth, 0), mirror: true, foot: true, blend: 0.012 * s,
        bones: [
          { name: "femur", reach: up(0.002, -0.62 * b.leg[0], 0.78 * b.leg[0]), hinge: across, min: -50, max: 50, swing: 12 },
          { name: "tibia", reach: up(-0.002, -0.86 * b.leg[1], -0.5 * b.leg[1]), hinge: across, min: -60, max: 70, swing: 6 },
          { name: "shank", reach: up(0, -0.93 * b.leg[2], 0.36 * b.leg[2]), hinge: across, min: -80, max: 60, swing: 6 },
          { name: "toe", reach: up(0, -0.0016, b.leg[3]), hinge: across, min: -60, max: 60, swing: 10 },
        ],
        sections: [
          { at: 0, width: 0.017 * g, height: 0.022 * g }, { at: 1, width: 0.0145 * g, height: 0.0175 * g }, { at: 1.5, width: 0.0085 * g, height: 0.0105 * g },
          { at: 1.86, width: 0.0046 * g, height: 0.0054 * g }, { at: 2.02, width: b.shank * 1.15 * s, height: b.shank * 1.25 * s }, { at: 2.2, width: b.shank * s, height: b.shank * 1.1 * s },
          { at: 2.85, width: b.shank * s, height: b.shank * 1.05 * s }, { at: 3, width: b.shank * 1.2 * s, height: b.shank * 1.15 * s }, { at: 3.5, width: b.shank * 0.86 * s, height: b.shank * 0.9 * s }, { at: 3.84, width: b.shank * 0.74 * s, height: b.shank * 0.78 * s }, { at: 4, width: b.shank * 0.5 * s, height: b.shank * 0.58 * s },
        ],
        tipEnd: 0.006 * s,
        tones: b.tones.length ? [{ at: 0, around: 90, color: b.tones.filter(o => o.at! <= 1).at(-1)!.color!, roughness: 0.8 }, { at: 1.94, color: b.tones.filter(o => o.at! <= 1).at(-1)!.color!, roughness: 0.8 }, { at: 2.02, color: b.skin, roughness: 0.5 }, { at: 3.82, color: b.skin, roughness: 0.5 }, { at: 3.9, color: claw, roughness: 0.3 }] : [],
        scales: [plumage(24, 0, 1.9), { from: 2, to: 3.84, rows: 8, aspect: 0.75, relief: 0.0002 * s, rim: 0.4 }],
      },
      toe("in", -0.42, 0.9, b.leg[3] * 0.78), toe("out", 0.5, 0.86, b.leg[3] * 0.8), toe("hind", -0.12, -0.99, b.leg[3] * 0.5),
      {
        name: "wing", parent: "chest", along: 0.72, offset: on(0.034 * b.girth, b.hang * b.girth, 0), mirror: true, blend: 0.012 * s, side: on(0, 0, -1 / s), curve: 0.2,
        bones: [
          { name: "shoulder", reach: on(0.011, 0.001, 0), hinge: { x: 0, y: 0, z: 1 }, min: -110, max: 110, swing: 110 },
          { name: "humerus", reach: on(b.arm[0] * 0.77, 0, -b.arm[0] * 0.64), hinge: { x: 0, y: 1, z: 0 }, min: -120, max: 120, swing: 60 },
          { name: "ulna", reach: on(b.arm[1] * 0.94, 0, b.arm[1] * 0.34), hinge: { x: 0, y: 1, z: 0 }, min: -160, max: 160, swing: 40 },
          { name: "hand", reach: on(b.arm[2] * 0.98, 0, -b.arm[2] * 0.19), hinge: { x: 0, y: 1, z: 0 }, min: -160, max: 160, swing: 40 },
        ],
        sections: [
          { at: 0, width: 0.02 * s, height: 0.011 * s }, { at: 1, width: 0.0165 * s, height: 0.0095 * s }, { at: 2, width: 0.0105 * s, height: 0.005 * s },
          { at: 3, width: 0.0072 * s, height: 0.0034 * s }, { at: 4, width: 0.0026 * s, height: 0.002 * s },
        ],
        tones: [{ at: 0, color: b.covert[0]!.color!, roughness: 0.8 }], scales: [{ ...plumage(22, 0, 4, 0.7), rim: 0.18 }],
        blades: [
          feather({ count: 5, bones: "tertial", tones: b.inner, marks: b.innerMarks, blades: [{ at: 1.35, around: 90, length: f.inner * 0.72 * s, width: f.width * 1.25 * s, sweep: 34, roll: 7, cup: 26, bend: 4 }, { at: 1.95, around: 90, length: f.inner * 0.95 * s, width: f.width * 1.25 * s, sweep: 30, roll: 7, cup: 26, bend: 4 }] }),
          feather({ count: f.secondaries, bones: "secondary", tones: b.inner, marks: b.innerMarks, blades: [{ at: 2.05, around: 90, length: f.inner * s, width: f.width * 1.2 * s, sweep: -24, roll: 7, cup: 26, bend: 5 }, { at: 2.95, around: 90, length: f.outer * s, width: f.width * 1.1 * s, sweep: -10, roll: 7, cup: 26, bend: 5 }] }),
          feather({ count: f.primaries, bones: "primary", tones: b.flight, blades: [{ at: 3.02, around: 90, length: f.outer * 1.05 * s, width: f.width * 1.05 * s, sweep: 6, roll: 7, cup: 26, bend: -2 }, { at: 3.72, around: 90, length: f.tip * s, width: f.width * 0.88 * s, sweep: 58, roll: 7, cup: 26, bend: -6 }, { at: 3.97, around: 90, length: f.tip * 0.97 * s, width: f.width * 0.72 * s, sweep: 79, roll: 7, cup: 26, bend: -8 }] }),
          // Great, middle and two rows of lesser coverts over the arm, from the edge of the wing back, and one below it.
          ...[{ k: 1, out: 0.56, face: 62 }, { k: 1, out: 0.38, face: 34 }, { k: 0.8, out: 0.27, face: 4 }, { k: 0.66, out: 0.2, face: -34 }, { k: 0.8, out: 0.5, face: 122 }].flatMap(({ k, out, face }, i): CreatureBlades[] => {
            const under = i === 4, cup = under ? -46 : 46;
            const row = (follows: string, count: number, from: CreatureBlade, to: CreatureBlade) => feather({ follows, count: Math.round(count / k), ...small, ...(i === 0 ? fringe : {}), tones: under ? b.covert.map(o => ({ ...o, color: rgb(o.color!.r * 1.15, o.color!.g * 1.15, o.color!.b * 1.15) })) : b.covert, marks: i === 0 ? b.covertMarks : [], blades: [{ around: face, lean: 90 - face, width: f.width * 1.15 * k * s, roll: 7, cup, ...from }, { around: face, lean: 90 - face, width: f.width * 1.05 * k * s, roll: 7, cup, ...to }] });
            return [
              row("tertial", 8, { at: under ? 1.3 : 0.55, length: f.inner * out * 0.9 * s, sweep: 34 }, { at: 1.95, length: f.inner * out * s, sweep: 30 }),
              row("secondary", f.secondaries + 1, { at: 2.03, length: f.inner * out * s, sweep: -24 }, { at: 2.97, length: f.outer * out * s, sweep: -8 }),
              row("primary", f.primaries, { at: 3.0, length: f.outer * out * 0.95 * s, sweep: 6 }, { at: 3.9, length: f.outer * out * 0.7 * s, sweep: 72 }),
            ];
          }),
        ],
      },
      {
        // Across the end of the trunk, so the tail's feathers stand in a row.
        name: "tail", parent: "pelvis", along: 0, offset: on(-0.013, 0.002, 0.004), side: on(0, 0, -1 / s), blend: 0.008 * s,
        bones: [{ name: "pygostyle", reach: on(0.026, 0, 0), hinge: across, min: -60, max: 60, swing: 30 }],
        sections: [{ at: 0, width: 0.009 * s, height: 0.006 * s }, { at: 0.5, width: 0.014 * s, height: 0.01 * s }, { at: 1, width: 0.009 * s, height: 0.006 * s }],
        tones: [{ at: 0, color: b.tones[0]!.color!, roughness: 0.8 }],
        blades: [
          feather({ count: tl.count, bones: "rectrix", tones: b.tailTones, blades: [{ at: 0.04, around: 90, length: tl.length * s, width: tl.width * s, sweep: -9, roll: 6, cup: 24 }, { at: 0.5, around: 90, length: tl.length * tl.notch * s, width: tl.width * s, sweep: 0, cup: 24 }, { at: 0.96, around: 90, length: tl.length * s, width: tl.width * s, sweep: 9, roll: -6, cup: 24 }] }),
          ...[60, 122].map(face => feather({ count: 9, follows: "rectrix", tones: [{ at: 0, color: b.tones[0]!.color!, roughness: 0.8 }], blades: [{ at: 0.03, around: face, lean: 90 - face, length: tl.length * 0.42 * s, width: tl.width * 1.1 * s, sweep: -8, roll: 6, cup: 24 }, { at: 0.5, around: face, lean: 90 - face, length: tl.length * 0.55 * s, width: tl.width * 1.2 * s, sweep: 0, cup: 24 }, { at: 0.97, around: face, lean: 90 - face, length: tl.length * 0.42 * s, width: tl.width * 1.1 * s, sweep: 8, roll: -6, cup: 24 }] })),
        ],
      },
    ],
  };
}

const slate = rgb(0.235, 0.26, 0.31), pale = rgb(0.36, 0.385, 0.44), coal = rgb(0.03, 0.031, 0.036), dusk = rgb(0.085, 0.088, 0.1);

/** A rock dove, 0.33 m long. */
export const pigeon = bird({
  size: 1, pitch: 22, girth: 1, neck: 1, throat: 1, head: 1, leg: [0.036, 0.042, 0.031, 0.026], shank: 0.0024,
  bill: { length: 0.0215, depth: 0.0048, hook: 0.0022, color: rgb(0.05, 0.045, 0.045), cere: 1 },
  arm: [0.043, 0.05, 0.05], hang: 0.02, feathers: { inner: 0.092, outer: 0.094, tip: 0.158, width: 0.02, secondaries: 11, primaries: 10 },
  tail: { length: 0.122, count: 12, width: 0.021, notch: 1.02 }, iris: rgb(0.62, 0.12, 0.01), eye: 1.2, lid: rgb(0.1, 0.09, 0.09),
  tones: [
    { at: 0, around: 0, color: rgb(0.5, 0.52, 0.56), roughness: 0.8 }, { at: 0, around: 150, color: slate, roughness: 0.8 },
    { at: 0.9, around: 0, color: pale, roughness: 0.78 }, { at: 0.9, around: 150, color: slate, roughness: 0.78 },
    { at: 2, around: 0, color: slate, roughness: 0.65 }, { at: 2, around: 150, color: rgb(0.17, 0.16, 0.21), roughness: 0.6, metalness: 0.15 },
    { at: 2.6, around: 0, color: rgb(0.08, 0.1, 0.115), roughness: 0.5, metalness: 0.4 }, { at: 2.6, around: 90, color: rgb(0.15, 0.085, 0.17), roughness: 0.42, metalness: 0.6 }, { at: 2.6, around: 170, color: rgb(0.16, 0.09, 0.18), roughness: 0.42, metalness: 0.6 },
    { at: 3.3, around: 0, color: rgb(0.05, 0.1, 0.085), roughness: 0.42, metalness: 0.55 }, { at: 3.3, around: 90, color: rgb(0.045, 0.17, 0.115), roughness: 0.38, metalness: 0.7 }, { at: 3.3, around: 170, color: rgb(0.06, 0.15, 0.12), roughness: 0.4, metalness: 0.65 },
    { at: 4.3, around: 0, color: rgb(0.075, 0.085, 0.1), roughness: 0.62, metalness: 0.2 }, { at: 5.2, around: 0, color: rgb(0.1, 0.112, 0.135), roughness: 0.75 },
  ],
  marks: [], skin: rgb(0.42, 0.075, 0.06),
  covert: [{ at: 0, color: pale, roughness: 0.75 }, { at: 1, color: rgb(0.4, 0.425, 0.48), roughness: 0.75 }],
  covertMarks: [{ from: 0.5, to: 1, size: { x: 0.0085, y: 0.05 }, soft: 0.15, color: coal, roughness: 0.65 }],
  inner: [{ at: 0.3, color: pale, roughness: 0.7 }, { at: 1, color: rgb(0.2, 0.215, 0.25), roughness: 0.7 }],
  innerMarks: [{ from: 0.52, to: 0.9, size: { x: 0.0105, y: 0.05 }, soft: 0.15, color: coal, roughness: 0.65 }],
  flight: [{ at: 0.2, color: rgb(0.22, 0.23, 0.26), roughness: 0.65 }, { at: 0.6, color: dusk, roughness: 0.6 }, { at: 1, color: rgb(0.05, 0.05, 0.055), roughness: 0.6 }],
  tailTones: [{ at: 0.3, color: slate, roughness: 0.7 }, { at: 0.74, color: rgb(0.2, 0.22, 0.26), roughness: 0.7 }, { at: 0.8, color: coal, roughness: 0.65 }, { at: 1, color: rgb(0.05, 0.052, 0.06), roughness: 0.65 }],
  edge: rgb(0.27, 0.285, 0.32), margin: 0.0022,
});

const olive = rgb(0.12, 0.095, 0.052), rust = rgb(0.52, 0.155, 0.032), ash = rgb(0.25, 0.25, 0.25), cream = rgb(0.6, 0.56, 0.5);

/** A European robin, 0.14 m long: the pigeon's description round, short-tailed and long-legged. */
export const robin = bird({
  size: 0.44, pitch: 34, girth: 1.34, neck: 0.56, throat: 1.62, head: 1.56, leg: [0.034, 0.05, 0.05, 0.032], shank: 0.0021,
  bill: { length: 0.0245, depth: 0.0046, hook: 0.0006, color: rgb(0.03, 0.026, 0.024), cere: 0 },
  arm: [0.03, 0.036, 0.034], hang: 0.027, feathers: { inner: 0.08, outer: 0.084, tip: 0.112, width: 0.0185, secondaries: 9, primaries: 10 },
  tail: { length: 0.112, count: 12, width: 0.018, notch: 0.95 }, iris: rgb(0.02, 0.012, 0.008), eye: 1.12, lid: rgb(0.3, 0.11, 0.035),
  tones: [
    { at: 0, around: 0, color: olive, roughness: 0.85 }, { at: 0, around: 75, color: olive, roughness: 0.85 }, { at: 0, around: 115, color: ash, roughness: 0.85 }, { at: 0, around: 160, color: cream, roughness: 0.85 },
    { at: 1.1, around: 0, color: olive, roughness: 0.85 }, { at: 1.1, around: 95, color: rgb(0.26, 0.235, 0.2), roughness: 0.85 }, { at: 1.1, around: 135, color: cream, roughness: 0.85 },
    { at: 1.4, around: 0, color: olive, roughness: 0.85 }, { at: 1.4, around: 62, color: olive, roughness: 0.85 }, { at: 1.4, around: 85, color: ash, roughness: 0.85 }, { at: 1.4, around: 120, color: rgb(0.55, 0.45, 0.35), roughness: 0.85 },
    { at: 1.65, around: 0, color: olive, roughness: 0.85 }, { at: 1.65, around: 60, color: olive, roughness: 0.85 }, { at: 1.65, around: 84, color: ash, roughness: 0.85 }, { at: 1.65, around: 108, color: rust, roughness: 0.85 },
    { at: 2.1, around: 0, color: olive, roughness: 0.85 }, { at: 2.1, around: 58, color: olive, roughness: 0.85 }, { at: 2.1, around: 80, color: ash, roughness: 0.85 }, { at: 2.1, around: 98, color: rust, roughness: 0.85 },
    { at: 4.4, around: 0, color: olive, roughness: 0.85 }, { at: 4.4, around: 62, color: olive, roughness: 0.85 }, { at: 4.4, around: 78, color: ash, roughness: 0.85 }, { at: 4.4, around: 92, color: rust, roughness: 0.85 },
    { at: 5.2, around: 0, color: olive, roughness: 0.85 }, { at: 5.2, around: 48, color: olive, roughness: 0.85 }, { at: 5.2, around: 60, color: rust, roughness: 0.85 },
    { at: 6, around: 0, color: olive, roughness: 0.85 }, { at: 6, around: 40, color: olive, roughness: 0.85 }, { at: 6, around: 54, color: rust, roughness: 0.85 },
  ],
  marks: [], skin: rgb(0.16, 0.085, 0.055),
  covert: [{ at: 0, color: olive, roughness: 0.8 }, { at: 1, color: rgb(0.135, 0.105, 0.058), roughness: 0.8 }], covertMarks: [],
  inner: [{ at: 0, color: rgb(0.08, 0.062, 0.04), roughness: 0.75 }, { at: 1, color: rgb(0.095, 0.072, 0.045), roughness: 0.75 }], innerMarks: [],
  flight: [{ at: 0, color: rgb(0.08, 0.062, 0.042), roughness: 0.7 }, { at: 1, color: rgb(0.06, 0.047, 0.034), roughness: 0.7 }],
  tailTones: [{ at: 0, color: rgb(0.11, 0.082, 0.048), roughness: 0.75 }, { at: 1, color: rgb(0.085, 0.062, 0.038), roughness: 0.75 }],
  edge: rgb(0.2, 0.15, 0.08), margin: 0.0025,
});
