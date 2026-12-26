import type { CreatureDesc, CreatureLimb, CreatureMark, CreatureScales, CreatureTone } from "@origingame/engine";

type V = { x: number; y: number; z: number };
const rgb = (r: number, g: number, b: number) => ({ r, g, b });
const both = [1, -1];
const v = (x: number, y: number, z: number): V => ({ x, y, z });

/** What one kind of insect differs from another by, in metres and degrees. */
export interface Insect {
  /** The middle of its body: half as wide, as high and as long. */
  thorax: V;
  head: V;
  /** Its colour goes over to its rim's. */
  eye: { size: V; out: number; up: number; color: ReturnType<typeof rgb>; rim: ReturnType<typeof rgb> };
  /** Its hind body: how long each segment is, and how wide and high it is from root to tip. */
  abdomen: { segments: number[]; width: number[]; droop: number; stalk: number };
  /** `at` is where on its head they stand: along it, and how far out and up in shares of it. */
  antenna: { length: number; thick: number; at: V };
  /** Its legs' bones, hip first, front, middle and hind, and how thick they are. */
  legs: [number, number, number, number][]; thick: number;
  /** How long the spines on its shins are, and how much wider than round its hind shins: a bee's baskets. */
  spine: number; basket: number;
  /** How far under its hips it stands. */
  stand: number;
  /** Its fore and hind wings: how long, how far each fans out from the way its front edge runs, and where on the thorax. */
  wings: { length: number; front: number; fan: number; at: number }[];
  /** The cells its wings' veins part them into: how long and how wide. */
  net: { x: number; y: number };
  tones: CreatureTone[]; seams: CreatureMark[]; plate: (k: number) => CreatureTone[]; marks: (k: number) => CreatureMark[]; leg: ReturnType<typeof rgb>; vein: ReturnType<typeof rgb>;
}

/** An insect standing with its wings spread, for og.Stroke to beat and og.Gait to walk on six legs. */
export function insect(b: Insect): CreatureDesc {
  const across = v(1, 0, 0), T = b.thorax, H = b.head, A = b.abdomen, t = b.thick, cell = T.y / 14;
  const shell = { roughness: 0.35 };
  const rings = Array.from({ length: 13 }, (_, k) => {
    const to = k / 12, { color: a, rim: c } = b.eye;
    return { around: k < 12 ? 40 + 6 * k : 180, color: rgb(a.r + (c.r - a.r) * to, a.g + (c.g - a.g) * to, a.b + (c.b - a.b) * to), roughness: 0.25 };
  });
  // Horn is never quite smooth.
  const horn = (rows: number, to: number): CreatureScales => ({ from: 0, to, rows, aspect: 0.8, relief: cell * 0.05, rim: 0.12, glint: 0.18, fray: 0.3 });
  const legs = b.legs.flatMap((l, i): CreatureLimb => {
    // Front legs reach ahead, hind ones behind; each knee stands above the body.
    const way = [38, -8, -48][i]! * Math.PI / 180, [out, on] = [Math.cos(way), Math.sin(way)], to = (d: number, y: number): V => v(d * out, y, d * on);
    const hinge = v(on, 0, -out);
    // The thigh rises as far as lets every foot reach the ground.
    const rise = (l[2] * 0.91 + l[3] * 0.39 + l[0] * 0.5 - b.stand) / l[1];
    return {
      name: `leg${i + 1}`, parent: "thorax", along: [0.78, 0.5, 0.2][i]!, offset: v(T.x * 0.5, -T.y * 0.72, 0), mirror: true, foot: true, part: `leg${i + 1}`, tipEnd: t * 1.4,
      bones: [
        { name: `coxa${i + 1}`, reach: to(l[0], -l[0] * 0.5), hinge, min: -40, max: 40, swing: 40 },
        { name: `femur${i + 1}`, reach: to(l[1] * Math.sqrt(1 - rise * rise), l[1] * rise), hinge, min: -70, max: 70, swing: 25 },
        { name: `tibia${i + 1}`, reach: to(l[2] * 0.42, -l[2] * 0.91), hinge, min: -70, max: 70, swing: 12 },
        { name: `tarsus${i + 1}`, reach: to(l[3] * 0.92, -l[3] * 0.39), hinge, min: -60, max: 60, swing: 20 },
      ],
      sections: [
        { at: 0, width: t * 1.5, height: t * 1.5 }, { at: 1, width: t * 1.1, height: t * 1.1 }, { at: 1.5, width: t * 1.5, height: t * 1.5 }, { at: 2, width: t * 0.9, height: t * 0.9 },
        { at: 2.7, width: t * 1.15 * (i === 2 ? b.basket : 1), height: t * 1.15 }, { at: 3, width: t * 0.8, height: t * 0.8 }, { at: 3.3, width: t * 0.66, height: t * 0.66 }, { at: 4, width: t * 0.45, height: t * 0.45 },
      ],
      tones: [{ at: 0, color: b.leg, ...shell }], scales: [horn(26, 4)],
      // Two combs of spines down each shin.
      blades: [60, 120].map(around => ({
        part: "spine", web: 0, count: 9, thick: t * 0.2, tones: [{ at: 0, color: b.leg, ...shell }],
        blades: [{ at: 2.15, around, length: b.spine, width: t * 0.22, sweep: 38 }, { at: 3.6, around, length: b.spine * 0.6, width: t * 0.16, sweep: 48 }],
      })),
    };
  });

  const n = A.segments.length, wide = (k: number) => A.width[Math.min(k, A.width.length - 1)]!;
  return {
    seed: 1, cell,
    limbs: [
      {
        name: "trunk", curve: 1, rootEnd: T.z * 0.4, tipEnd: T.z * 0.35,
        bones: [{ name: "thorax", reach: v(0, 0, T.z * 1.3), hinge: across, min: -5, max: 5 }],
        sections: [{ at: 0, width: T.x * 0.72, height: T.y * 0.75 }, { at: 0.5, width: T.x, height: T.y }, { at: 1, width: T.x * 0.7, height: T.y * 0.7 }],
        tones: b.tones, marks: b.seams, scales: [horn(70, 1)],
      },
      {
        name: "head", parent: "thorax", along: 1, offset: v(0, 0, T.z * 0.2), part: "head", curve: 1, rootEnd: H.z * 0.3, tipEnd: H.z * 0.5,
        bones: [{ name: "neck", reach: v(0, -H.y * 0.05, T.z * 0.2), hinge: across, min: -20, max: 20, swing: 20 }, { name: "skull", reach: v(0, -H.y * 0.3, H.z * 1.2), hinge: across, min: -40, max: 40, swing: 40 }],
        sections: [{ at: 0, width: H.x * 0.25, height: H.y * 0.3 }, { at: 1, width: H.x * 0.62, height: H.y * 0.66 }, { at: 1.5, width: H.x, height: H.y }, { at: 2, width: H.x * 0.66, height: H.y * 0.7 }],
        masses: both.map(k => ({ at: 1.5, offset: v(k * b.eye.out, b.eye.up, 0), radius: b.eye.size, part: "eye", rings })),
        tones: [{ at: 0, color: b.tones[0]!.color!, ...shell }],
      },
      {
        name: "antenna", parent: "skull", along: b.antenna.at.z, offset: v(H.x * b.antenna.at.x, H.y * b.antenna.at.y, 0), mirror: true, part: "antenna", tipEnd: b.antenna.thick,
        bones: [{ name: "scape", reach: v(b.antenna.length * 0.16, b.antenna.length * 0.36, b.antenna.length * 0.12), hinge: across, min: -40, max: 40, swing: 40 }, { name: "flagellum", reach: v(b.antenna.length * 0.2, -b.antenna.length * 0.1, b.antenna.length * 0.55), hinge: across, min: -40, max: 40, swing: 40 }],
        sections: [{ at: 0, width: b.antenna.thick, height: b.antenna.thick }, { at: 2, width: b.antenna.thick * 0.9, height: b.antenna.thick * 0.9 }],
        tones: [{ at: 0, color: b.leg, ...shell }],
      },
      ...A.segments.map((long, k): CreatureLimb => {
        const droop = (A.droop * (k + 0.5) / n) * Math.PI / 180, [w0, w1] = [wide(k), wide(k + 1)], lap = long * 0.16;

        // Each plate laps over the front of the next.
        return {
          name: `seg${k + 1}`, parent: k ? `seg${k}` : "thorax", along: k ? 1 : 0, offset: k ? v(0, 0, 0) : v(0, -T.y * 0.1, -T.z * 0.3), part: `plate${k % 2}`, rootEnd: k ? lap : A.stalk, tipEnd: k === n - 1 ? long * 0.7 : lap * 0.6,
          bones: [{ name: `seg${k + 1}`, reach: v(0, -Math.sin(droop) * long, -Math.cos(droop) * long), hinge: across, min: -12, max: 12, swing: 8 }],
          side: v(-1, 0, 0),
          sections: [{ at: 0, width: w0 * 0.93, height: w0 * 0.86 }, { at: 0.35, width: (w0 + w1) * 0.5, height: (w0 + w1) * 0.46 }, { at: 0.9, width: w1 * 1.02, height: w1 * 0.94 }, { at: 1, width: w1 * 0.97, height: w1 * 0.9 }],
          tones: b.plate(k), marks: b.marks(k), scales: [horn(80, 1)],
        };
      }),
      ...legs,
      ...b.wings.map((w, i): CreatureLimb => ({
        name: `wing${i + 1}`, parent: "thorax", along: w.at, offset: v(T.x * 0.66, T.y * 0.7, 0), mirror: true, part: "hinge",
        bones: [{ name: `wing${i + 1}`, reach: v(0, 0, -T.z * 0.28), hinge: v(0, 0, 1), min: -100, max: 100, swing: 100 }],
        sections: [{ at: 0, width: t * 0.9, height: t * 0.9 }, { at: 1, width: t * 0.7, height: t * 0.7 }],
        tones: [{ at: 0, color: b.tones[0]!.color!, ...shell }],
        // One sheet: its veins run out from the hinge, cross veins between them.
        blades: [{
          part: "wing", web: 1, count: 9, thick: t * 0.12, shaft: { color: b.vein, width: t * 0.6 }, margin: { color: b.vein, width: t * 0.4 }, marginStrength: 1, barbs: w.length / 26, barbAngle: 90, barbRelief: t * 0.05,
          // The veins' colour, and clear cells in it.
          tones: [{ at: 0, color: b.vein, roughness: 0.3, opacity: 0.2 }],
          marks: [{ size: { x: b.net.x * 0.55, y: b.net.y * 0.62 }, spacing: b.net, stray: 0.06, soft: 0.1, color: rgb(0.24, 0.23, 0.19), roughness: 0.2 }],
          blades: [
            { at: 0, around: 90, length: w.length * 0.93, width: t * 0.6, sweep: w.front },
            { at: 0.2, around: 90, length: w.length, width: t * 0.4, sweep: w.front + w.fan * 0.2 },
            { at: 0.6, around: 90, length: w.length * 0.93, width: t * 0.4, sweep: w.front + w.fan * 0.6 },
            { at: 1, around: 90, length: w.length * 0.62, width: t * 0.4, sweep: w.front + w.fan },
          ],
        }],
      })),
    ],
  };
}

const umber = rgb(0.05, 0.028, 0.014), honey = rgb(0.42, 0.2, 0.05), straw = rgb(0.5, 0.36, 0.17);

/** A honey bee worker, 13 mm long. */
export const bee = insect({
  thorax: v(0.0019, 0.0019, 0.0021), head: v(0.0018, 0.0017, 0.001), eye: { size: v(0.00055, 0.0012, 0.0007), out: 0.0014, up: 0.0002, color: rgb(0.012, 0.009, 0.008), rim: rgb(0.02, 0.013, 0.01) },
  abdomen: { segments: [0.0011, 0.0014, 0.0014, 0.0013, 0.0011, 0.001], width: [0.0011, 0.002, 0.0022, 0.0021, 0.0018, 0.0013, 0.0006], droop: 26, stalk: 0.0004 },
  antenna: { length: 0.0042, thick: 0.00013, at: v(0.22, 0.6, 0.62) }, legs: [[0.0008, 0.0021, 0.002, 0.0019], [0.0008, 0.0023, 0.0023, 0.0021], [0.0009, 0.0026, 0.0031, 0.0026]], thick: 0.0002, spine: 0.00034, basket: 1.9,
  wings: [{ length: 0.0092, front: -4, fan: 26, at: 0.72 }, { length: 0.0064, front: 24, fan: 32, at: 0.45 }], net: { x: 0.0019, y: 0.0009 }, stand: 0.0028,
  tones: [{ at: 0, color: rgb(0.09, 0.055, 0.025), roughness: 0.75 }],
  plate: k => (k < 5 ? [{ at: 0, color: k < 3 ? honey : straw, roughness: 0.38 }, { at: 0.5, color: k < 3 ? honey : umber, roughness: 0.34 }, { at: 0.62, color: umber, roughness: 0.3 }] : [{ at: 0, color: umber, roughness: 0.3 }]),
  seams: [], marks: () => [], leg: rgb(0.035, 0.02, 0.012), vein: rgb(0.12, 0.06, 0.025),
});

const sky = rgb(0.06, 0.24, 0.42), pitch = rgb(0.012, 0.013, 0.016);

/** An emperor dragonfly, 76 mm long: the bee's description with ten long segments and four equal wings. */
export const dragonfly = insect({
  thorax: v(0.0046, 0.0062, 0.0068), head: v(0.0044, 0.0036, 0.0022), eye: { size: v(0.0032, 0.0034, 0.003), out: 0.0026, up: 0.0009, color: rgb(0.03, 0.12, 0.13), rim: rgb(0.06, 0.14, 0.04) },
  abdomen: { segments: [0.003, 0.004, 0.0056, 0.0062, 0.0062, 0.0062, 0.006, 0.0052, 0.004, 0.003], width: [0.0034, 0.0033, 0.0024, 0.0019, 0.0019, 0.002, 0.0021, 0.0022, 0.0021, 0.0018, 0.0012], droop: 6, stalk: 0.001 },
  antenna: { length: 0.0055, thick: 0.00012, at: v(0.14, 0.42, 1) }, legs: [[0.002, 0.006, 0.0055, 0.0035], [0.002, 0.0075, 0.007, 0.004], [0.0022, 0.01, 0.0095, 0.0045]], thick: 0.0004, spine: 0.0015, basket: 1,
  wings: [{ length: 0.05, front: -6, fan: 13, at: 0.72 }, { length: 0.048, front: 7, fan: 19, at: 0.36 }], net: { x: 0.0021, y: 0.0013 }, stand: 0.009,
  tones: [{ at: 0, color: rgb(0.11, 0.24, 0.05), roughness: 0.5 }],
  plate: () => [{ at: 0, around: 0, color: pitch, roughness: 0.3 }, { at: 0, around: 30, color: sky, roughness: 0.35 }, { at: 0.8, around: 0, color: pitch, roughness: 0.3 }, { at: 0.8, around: 40, color: sky, roughness: 0.35 }, { at: 0.97, color: pitch, roughness: 0.3 }],
  seams: [{ from: 0.2, to: 0.85, above: 25, below: 150, size: { x: 0.00022, y: 0.0062 }, spacing: { x: 0.0026, y: 0 }, soft: 0.5, color: pitch, roughness: 0.4 }],
  marks: () => [], leg: rgb(0.02, 0.014, 0.012), vein: rgb(0.03, 0.022, 0.016),
});
