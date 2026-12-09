import { file, ref } from "@origingame/engine/author";

// The shrine's guardian: a golem of separate mossy stones held together by
// nothing, rigged as bones (art/prepare.ts measured each stone's box in the
// 104 x 104 texture). Rig pixels are the texture's, 16 a metre, y up from
// the root between its feet. Clips: idle (it floats, its pebbles orbit),
// slam (the near fist rises and comes down; "impact" when it lands), hurt,
// and break (it falls apart).
type Rect = [number, number, number, number];
/** A stone's centre in rig space: x from the texture's middle, y up from its bottom. */
const centre = ([x, y, w, h]: Rect): [number, number] => [x + w / 2 - 52, 104 - (y + h / 2)];
const minus = (a: [number, number], b: [number, number]): [number, number] => [a[0] - b[0], a[1] - b[1]];

const STONES: Record<string, Rect> = {
  head: [34, 7, 28, 27],
  torso: [29, 31, 48, 46],
  fistNear: [71, 43, 31, 43],
  fistFar: [2, 45, 27, 32],
  pebble1: [69, 22, 8, 8],
  pebble2: [77, 30, 6, 7],
  pebble3: [23, 33, 8, 10],
  pebble4: [27, 69, 7, 8],
  pebble5: [54, 75, 16, 15],
  pebble6: [39, 76, 6, 6],
  pebble7: [69, 86, 4, 5],
};
const torso = centre(STONES.torso!);
const bones = [
  { name: "root", at: [0, 0] as [number, number] },
  { name: "torso", parent: "root", at: torso },
  ...Object.keys(STONES)
    .filter((s) => s !== "torso")
    .map((s) => ({ name: s, parent: "torso", at: minus(centre(STONES[s]!), torso) })),
];
// Back to front: the far fist and the pebbles behind, the body, the head, the near fist.
const ORDER = ["fistFar", "pebble3", "pebble4", "pebble6", "torso", "pebble5", "pebble7", "head", "pebble1", "pebble2", "fistNear"];
// The near fist's striking box (og.anim.skeleton2dBoxes, src/guardian.ts), on a slot of its own on the fist's bone.
const [, , fw, fh] = STONES.fistNear!;
const slots = [...ORDER.map((s) => ({ name: s, bone: s, attachment: s })), { name: "fistBox", bone: "fistNear", attachment: "fist" }];
const attachments = {
  ...Object.fromEntries(ORDER.map((s) => [s, { kind: "region" as const, slot: s, rect: STONES[s]! }])),
  fist: { kind: "box" as const, slot: "fistBox", polygon: [[-fw / 2, -fh / 2], [fw / 2, -fh / 2], [fw / 2, fh / 2], [-fw / 2, fh / 2]] as [number, number][] },
};

type V2 = [number, number];
const v = (x: number, y: number): V2 => [x, y];
const move = (bone: string, keys: [number, V2][]) => ({ bone, translate: keys.map(([time, value]) => ({ time, value })) });
const turn = (bone: string, keys: [number, number][]) => ({ bone, rotate: keys.map(([time, degrees]) => ({ time, value: { degrees } })) });
const smooth = { kind: "bezier" as const, points: [0.4, 0, 0.6, 1] };
const ease = <T extends { time: number }>(keys: T[]) => keys.map((k) => ({ ...k, ease: smooth }));

// Each pebble drifts on a little loop of its own, out of phase with the others.
const pebbles = [1, 2, 3, 4, 5, 6, 7].map((i) => {
  const r = 2 + (i % 3);
  const p = (i * 0.29) % 1;
  const k = (t: number): V2 => [Math.round(r * Math.cos(2 * Math.PI * (t / 2 + p))), Math.round(r * Math.sin(2 * Math.PI * (t / 2 + p)))];
  return move(`pebble${i}`, [0, 0.5, 1, 1.5, 2].map((t) => [t, k(t)]));
});

const idle = {
  name: "idle",
  duration: 2,
  looping: true,
  bones: [
    { bone: "torso", translate: ease([{ time: 0, value: v(0, 0) }, { time: 1, value: v(0, 3) }, { time: 2, value: v(0, 0) }]) },
    { bone: "head", translate: ease([{ time: 0, value: v(0, 1) }, { time: 1.2, value: v(0, 4) }, { time: 2, value: v(0, 1) }]), rotate: ease([{ time: 0, value: { degrees: -2 } }, { time: 1, value: { degrees: 2 } }, { time: 2, value: { degrees: -2 } }]) },
    { bone: "fistNear", translate: ease([{ time: 0, value: v(0, 0) }, { time: 0.8, value: v(1, 4) }, { time: 2, value: v(0, 0) }]) },
    { bone: "fistFar", translate: ease([{ time: 0, value: v(0, 3) }, { time: 1.1, value: v(-1, -1) }, { time: 2, value: v(0, 3) }]) },
    ...pebbles,
  ],
};

const slam = {
  name: "slam",
  duration: 1.5,
  looping: false,
  events: [{ time: 0.72, value: "impact" }],
  bones: [
    turn("torso", [[0, 0], [0.55, 8], [0.72, -10], [1.05, -10], [1.5, 0]]),
    move("torso", [[0, [0, 0]], [0.55, [-3, 6]], [0.72, [4, -6]], [1.05, [4, -6]], [1.5, [0, 0]]]),
    { bone: "fistNear", translate: [
      { time: 0, value: v(0, 0), ease: smooth },
      { time: 0.55, value: v(-8, 44) },
      { time: 0.72, value: v(14, -20) },
      { time: 1.05, value: v(14, -20), ease: smooth },
      { time: 1.5, value: v(0, 0) },
    ], rotate: [
      { time: 0, value: { degrees: 0 } },
      { time: 0.55, value: { degrees: 30 } },
      { time: 0.72, value: { degrees: -15 } },
      { time: 1.05, value: { degrees: -15 } },
      { time: 1.5, value: { degrees: 0 } },
    ] },
    move("head", [[0, [0, 0]], [0.55, [-2, 3]], [0.72, [3, -3]], [1.05, [3, -3]], [1.5, [0, 0]]]),
    move("fistFar", [[0, [0, 0]], [0.55, [-6, 6]], [0.72, [2, -4]], [1.5, [0, 0]]]),
  ],
};

const hurt = {
  name: "hurt",
  duration: 0.36,
  looping: false,
  bones: [
    turn("torso", [[0, 0], [0.06, -7], [0.16, 5], [0.26, -2], [0.36, 0]]),
    move("head", [[0, [0, 0]], [0.08, [-4, 2]], [0.2, [2, 0]], [0.36, [0, 0]]]),
    move("fistNear", [[0, [0, 0]], [0.08, [4, 3]], [0.36, [0, 0]]]),
    move("fistFar", [[0, [0, 0]], [0.08, [-4, 3]], [0.36, [0, 0]]]),
  ],
};

// It falls apart: the torso sinks to rest on the ground, each other stone
// (its offset is in the torso's frame) drops to the ground, turning, then
// they all fade.
const sink = STONES.torso![3] / 2 - torso[1];
const groundY = (s: string) => STONES[s]![3] / 2 - centre(STONES[s]!)[1] - sink;
const fall = (s: string, dx: number, deg: number, t0: number) => ({
  bone: s,
  translate: [{ time: 0, value: v(0, 0) }, { time: t0, value: v(dx * 0.3, 6), ease: smooth }, { time: t0 + 0.45, value: v(dx, groundY(s)) }, { time: 2, value: v(dx, groundY(s)) }],
  rotate: [{ time: 0, value: { degrees: 0 } }, { time: t0 + 0.45, value: { degrees: deg } }, { time: 2, value: { degrees: deg } }],
});
const breakApart = {
  name: "break",
  duration: 2,
  looping: false,
  events: [{ time: 0.75, value: "crumble" }],
  bones: [
    { bone: "torso", translate: [{ time: 0, value: v(0, 0) }, { time: 0.4, value: v(0, 4), ease: smooth }, { time: 0.75, value: v(0, sink) }, { time: 2, value: v(0, sink) }] },
    fall("head", -14, -40, 0.35),
    fall("fistNear", 10, 25, 0.25),
    fall("fistFar", -6, -30, 0.3),
    ...[1, 2, 3, 4, 5, 6, 7].map((i) => fall(`pebble${i}`, ((i * 37) % 20) - 10, (i * 53) % 90, 0.1 + i * 0.03)),
  ],
  slots: ORDER.map((s) => ({ slot: s, color: [{ time: 0, value: [1, 1, 1, 1] }, { time: 1.4, value: [1, 1, 1, 1] }, { time: 2, value: [1, 1, 1, 0] }] })),
};

export default file.rig2d({
  texture: ref("base/golem/stones"),
  unit: 16,
  filter: "nearest",
  rig: { bones, slots, attachments, clips: [idle, slam, hurt, breakApart] },
});
