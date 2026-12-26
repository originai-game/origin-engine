import type { CreatureBlades, CreatureDesc, CreatureLimb, CreatureTone } from "@origingame/engine";
import { bird, type Bird } from "./bird.ts";
import { deer } from "./deer.ts";
import { fox } from "./fox.ts";

const rgb = (r: number, g: number, b: number) => ({ r, g, b });
type Color = ReturnType<typeof rgb>;
/** Where a limb taken from another animal hangs. */
type Seat = Required<Pick<CreatureLimb, "parent" | "along" | "offset">>;

/** What one mixed creature differs from another by: a four-legged one's body and what it has of a bird. */
export interface Mixed {
  beast: CreatureDesc;
  /** The beast's limbs it goes without. */
  without: string[];
  /** Its coat over the beast's: short enough for folded wings to lie on. */
  coat: number;
  /** Its skin under that, and what is painted elsewhere. */
  skin: Color; horn?: Color;
  bird: Bird;
  wings: Seat;
  /** Where along the trunk, in bones, small feathers cover the wings' roots. */
  mantle: [number, number];
  /** The bird's neck and head, as thick as this at the root, with a hooked bill of these colours and a brow that far over its eyes, in the bird's measures. */
  head?: Seat & { width: number; height: number; cere: Color; bill: Color; brow: number };
  /** Its tail, of a bird of this size. */
  tail?: Seat & { size: number };
}

/** `limbs` of another animal, their bones named after it so none meets one of its host's. */
const graft = (limbs: readonly CreatureLimb[], seat: Seat, of = "bird"): CreatureLimb[] => {
  const own = new Set(limbs.flatMap(l => l.bones!.map(b => b.name)));
  return limbs.map((l, i) => ({
    ...l, name: `${of}-${l.name}`, parent: own.has(l.parent!) ? `${of}-${l.parent}` : l.parent!, ...(i === 0 ? seat : {}),
    bones: l.bones!.map(b => ({ ...b, name: `${of}-${b.name}` })),
    // Where feathers grow no hair does.
    sections: l.sections!.map(s => ({ ...s, density: 0 })),
    blades: (l.blades ?? []).map(r => ({ ...r, ...(r.bones ? { bones: `${of}-${r.bones}` } : {}), ...(r.follows ? { follows: `${of}-${r.follows}` } : {}) })),
  }));
};

/** A limb of a trunk's bones from the `from`th on: a bird's neck and head, which its trunk runs into. */
const upper = (l: CreatureLimb, name: string, from: number): CreatureLimb => {
  const on = <T extends { at?: number }>(list: readonly T[] | undefined): T[] => (list ?? []).filter(x => x.at! >= from).map(x => ({ ...x, at: x.at! - from }));
  const run = <T extends { from?: number; to?: number }>(list: readonly T[] | undefined): T[] => (list ?? []).filter(x => x.to! > from).map(x => ({ ...x, from: Math.max(0, x.from! - from), to: x.to! - from }));
  return { ...l, name, rootEnd: 0, bones: l.bones!.slice(from), sections: on(l.sections), masses: on(l.masses), tones: on(l.tones), marks: run(l.marks), scales: run(l.scales), blades: [] };
};

/** A beast with a bird's wings, and its head or its tail: every limb is one of theirs. */
export function mixed(m: Mixed): CreatureDesc {
  const b = bird(m.bird), limb = (name: string) => b.limbs!.find(l => l.name === name)!, trunk = limb("trunk"), s = m.bird.size;
  const bare: CreatureTone[] = [{ at: 0, color: m.skin, roughness: 0.8 }];
  const body = m.beast.limbs!.filter(l => !m.without.includes(l.name!)).map((l, i): CreatureLimb => ({
    ...l, tones: l.part === "antler" ? [{ at: 0, color: m.horn!, roughness: 0.6 }] : bare,
    sections: l.sections!.map(x => ({ ...x, coat: (x.coat ?? 0) * m.coat })),
    ...(i === 0 ? { blades: trunk.blades!.map(r => ({ ...r, blades: r.blades!.map((x, k) => ({ ...x, at: m.mantle[k]! })) })) } : {}),
  }));
  const parts: CreatureLimb[] = [];
  if (m.head) {
    const { width, height, cere, bill, brow, ...seat } = m.head, h = m.bird.head * s, d = m.bird.bill.depth * s, neck = upper(trunk, "neck", 2), thick = neck.sections!.filter(x => x.at! >= 1).map(x => (x.at! > 2.5 ? { ...x, height: x.height! * 0.86 } : x));
    // Its hackles run down over the beast's coat.
    const [dark, gold] = [m.bird.covert, m.bird.tones.filter(t => !t.around).at(-2)!.color!], blend = (t: number) => (k: "r" | "g" | "b") => dark.at(-1)!.color![k] * (1 - t) + gold[k] * t;
    // Its hackles run down over the beast's coat, smaller and paler up to its crown and its chin.
    const hackles = [12, 36, 60, 84, 108, 132, 156].flatMap((round, i) => [1, -1].flatMap(k => [0, 1, 2].map((part): CreatureBlades => {
      const c = blend(part / 2), color = rgb(c("r"), c("g"), c("b")), off = 0.13 * (i % 2), ends = [0.1, 1.45, 2.35, i < 2 ? 3.3 : i < 5 ? 2.85 : 3.1], size = [0.046, 0.031, 0.02, 0.012];
      const at = (n: number, up: number) => ({ at: up + off, around: k * round, length: size[n]! * s, width: size[n]! * 0.56 * s, sweep: -80 - 2 * n, bow: -10, roll: -90, cup: 40 });
      return { ...trunk.blades![0]!, count: 6 + part, tones: [{ at: 0, color: rgb(color.r * 0.75, color.g * 0.75, color.b * 0.75), roughness: 0.8 }, { at: 1, color, roughness: 0.75 }], shaft: { color: rgb(color.r * 0.6, color.g * 0.6, color.b * 0.6), width: 0.0003 * s }, blades: [at(part, ends[part]!), at(part + 1, ends[part + 1]! - 0.12)] };
    })));
    const brows = [1, -1].map(k => ({ at: 3.52, offset: { x: k * 0.0118 * h, y: 0.0074 * h, z: 0 }, radius: { x: brow * h, y: 0.0024 * h, z: 0.0105 * h }, blend: 0.003 * h }));
    const at = m.bird.bill.length * s, across = { x: 1, y: 0, z: 0 };
    const hook: CreatureLimb = {
      ...limb("bill"), masses: [], marks: [], curve: 1, tipEnd: d * 0.4, offset: { x: 0, y: d * 0.1, z: -0.002 * s },
      bones: [{ name: "bill", reach: { x: 0, y: -0.08 * at, z: 0.72 * at }, hinge: across, min: -5, max: 5 }, { name: "nail", reach: { x: 0, y: -0.62 * at, z: 0.26 * at }, hinge: across, min: -5, max: 5 }],
      sections: [{ at: 0, width: d * 0.86, height: d }, { at: 0.5, width: d * 0.72, height: d * 0.92 }, { at: 1, width: d * 0.48, height: d * 0.68 }, { at: 1.6, width: d * 0.24, height: d * 0.34 }, { at: 2, width: d * 0.1, height: d * 0.14 }],
      tones: [{ at: 0, color: cere, roughness: 0.45 }, { at: 0.62, color: cere, roughness: 0.45 }, { at: 0.8, color: bill, roughness: 0.28 }, { at: 2, color: rgb(0.02, 0.02, 0.022), roughness: 0.25 }],
    };
    const jaw = { ...limb("jaw"), length: 0.62, offset: { x: 0, y: -0.62 * d, z: 0 }, tones: [{ at: 0, color: cere, roughness: 0.45 }, { at: 0.5, color: bill, roughness: 0.35 }] };
    parts.push(...graft([{ ...neck, sections: [{ at: 0, width, height }, ...thick], masses: [...neck.masses!, ...brows], blades: hackles, blend: height }, hook, jaw], seat));
  }
  parts.push(...graft([limb("wing")], m.wings));
  if (m.tail) {
    const { size, ...seat } = m.tail;
    parts.push(...graft([bird({ ...m.bird, size }).limbs!.find(l => l.name === "tail")!], seat));
  }
  return { ...m.beast, limbs: [...body, ...parts] };
}

const earth = rgb(0.075, 0.042, 0.02), gold = rgb(0.4, 0.235, 0.085), bark = rgb(0.045, 0.027, 0.015);
const eagle: Bird = {
  size: 2.5, pitch: 0, girth: 1, neck: 1.12, throat: 1, head: 1.06, leg: [0.036, 0.042, 0.031, 0.026], shank: 0.0024,
  bill: { length: 0.0215, depth: 0.0088, hook: 0.0085, color: rgb(0.05, 0.048, 0.05), cere: 0 },
  arm: [0.046, 0.054, 0.05], hang: 0.02, feathers: { inner: 0.082, outer: 0.09, tip: 0.17, width: 0.021, secondaries: 13, primaries: 10 },
  tail: { length: 0.12, count: 12, width: 0.026, notch: 1.02 }, iris: rgb(0.6, 0.26, 0.02), eye: 1.12, lid: rgb(0.3, 0.2, 0.03),
  tones: [{ at: 0, color: earth, roughness: 0.8 }, { at: 2, color: earth, roughness: 0.8 }, { at: 3, color: rgb(0.17, 0.092, 0.036), roughness: 0.8 }, { at: 4.2, around: 0, color: gold, roughness: 0.8 }, { at: 4.2, around: 150, color: rgb(0.22, 0.12, 0.045), roughness: 0.8 }, { at: 5.6, color: rgb(0.27, 0.15, 0.055), roughness: 0.8 }],
  marks: [], skin: rgb(0.5, 0.32, 0.03),
  covert: [{ at: 0, color: earth, roughness: 0.75 }, { at: 1, color: rgb(0.16, 0.088, 0.036), roughness: 0.75 }], covertMarks: [],
  inner: [{ at: 0, color: rgb(0.13, 0.085, 0.05), roughness: 0.7 }, { at: 1, color: bark, roughness: 0.7 }], innerMarks: [],
  flight: [{ at: 0.2, color: rgb(0.1, 0.068, 0.042), roughness: 0.65 }, { at: 0.6, color: bark, roughness: 0.6 }],
  tailTones: [{ at: 0.3, color: rgb(0.12, 0.08, 0.05), roughness: 0.7 }, { at: 1, color: bark, roughness: 0.65 }],
  edge: rgb(0.3, 0.19, 0.08), margin: 0.002,
};

/** A griffin: a fox's body and tail with an eagle's head and wings, 0.8 m long. */
export const griffin = mixed({
  beast: fox, without: ["neck", "head", "jaw", "ear"], coat: 0.6, skin: rgb(0.34, 0.19, 0.075),
  bird: eagle, wings: { parent: "ribs", along: 0.7, offset: { x: 0.03, y: 0.044, z: 0 } }, mantle: [2.2, 3.4],
  head: { parent: "chest", along: 0.6, offset: { x: 0, y: 0.012, z: 0 }, width: 0.046, height: 0.06, cere: rgb(0.55, 0.33, 0.03), bill: rgb(0.06, 0.06, 0.065), brow: 0.0056 },
});

const snow = rgb(0.62, 0.6, 0.56), smoke = rgb(0.16, 0.16, 0.17), mist = rgb(0.4, 0.4, 0.4);

/** A peryton: a stag with a crane's wings and tail, 1.5 m high at the head. */
export const peryton = mixed({
  beast: deer, without: ["tail"], coat: 0.8, skin: rgb(0.2, 0.11, 0.055), horn: rgb(0.2, 0.13, 0.075),
  bird: {
    ...eagle, size: 6.4, tail: { length: 0.14, count: 12, width: 0.029, notch: 1.1 },
    feathers: { inner: 0.086, outer: 0.096, tip: 0.15, width: 0.02, secondaries: 14, primaries: 10 },
    tones: [{ at: 0, color: snow, roughness: 0.8 }], covert: [{ at: 0, color: mist, roughness: 0.75 }, { at: 1, color: snow, roughness: 0.75 }],
    inner: [{ at: 0, color: snow, roughness: 0.7 }, { at: 1, color: mist, roughness: 0.7 }],
    flight: [{ at: 0.25, color: mist, roughness: 0.65 }, { at: 0.55, color: smoke, roughness: 0.6 }],
    tailTones: [{ at: 0.4, color: snow, roughness: 0.7 }, { at: 1, color: smoke, roughness: 0.65 }], edge: rgb(0.3, 0.3, 0.31),
  },
  wings: { parent: "ribs", along: 0.62, offset: { x: 0.075, y: 0.115, z: 0 } }, mantle: [2.1, 3.3],
  tail: { parent: "pelvis", along: 0.05, offset: { x: -0.045, y: 0.045, z: -0.02 }, size: 3.4 },
});
