import { euler } from "./mesh.ts";

// A walk under a load, from the angles a walking person's joints pass through:
// the hips rise and fall as far as the standing leg makes them, a foot is flat
// while it bears, each arm swings against its leg. Bones
// rest unturned, so every key is a turn about the body's own axes.

type Curve = [number, number][];
const HIP: Curve = [[0, 24], [0.1, 22], [0.2, 14], [0.3, 5], [0.4, -4], [0.5, -11], [0.6, -5], [0.7, 10], [0.8, 21], [0.9, 25.5], [1, 24]];
const KNEE: Curve = [[0, 7], [0.1, 17], [0.2, 17], [0.3, 11], [0.4, 7], [0.5, 12], [0.6, 36], [0.7, 58], [0.8, 50], [0.9, 19], [1, 7]];
const FOOT: Curve = [[0, -15], [0.08, 0], [0.38, 0], [0.5, 17], [0.6, 44], [0.7, 36], [0.8, 6], [0.9, -10], [1, -15]];
const read = (c: Curve, at: number) => {
  const p = at - Math.floor(at); let i = 1; while (i < c.length - 1 && c[i]![0] < p) i++;
  const n = c.length - 1, a = c[i - 1]!, b = c[i]!, before = i > 1 ? c[i - 2]! : [c[n - 1]![0] - 1, c[n - 1]![1]], after = i < n ? c[i + 1]! : [c[1]![0] + 1, c[1]![1]];
  const h = b[0] - a[0], t = (p - a[0]) / h, m0 = (b[1] - before[1]!) / (b[0] - before[0]!) * h, m1 = (after[1]! - a[1]) / (after[0]! - a[0]) * h, t2 = t * t, t3 = t2 * t;
  return (2 * t3 - 3 * t2 + 1) * a[1] + (t3 - 2 * t2 + t) * m0 + (3 * t2 - 2 * t3) * b[1] + (t3 - t2) * m1;
};
const R = Math.PI / 180;
/** The leg from the hip joint: thigh, shin, and the sole's heel and ball from the ankle, forward and up. */
const THIGH = [-0.031, -0.397] as const, SHIN = [-0.039, -0.374] as const, HEEL = [-0.05, -0.085] as const, BALL = [0.131, -0.085] as const;
const spin = ([z, y]: readonly [number, number], deg: number): [number, number] => { const c = Math.cos(deg * R), s = Math.sin(deg * R); return [z * c + y * s, y * c - z * s]; };
const leg = (p: number) => { const hip = -read(HIP, p), knee = read(KNEE, p), foot = read(FOOT, p); return { hip, knee, foot, ankle: foot - hip - knee, toe: p % 1 > 0.38 && p % 1 < 0.66 ? -0.75 * foot : 0 }; };
const sole = (p: number) => { const l = leg(p), a = spin(THIGH, l.hip), b = spin(SHIN, l.hip + l.knee), at = (q: readonly [number, number]) => { const c = spin(q, l.foot); return [a[0] + b[0] + c[0], a[1] + b[1] + c[1]] as const; }; return { heel: at(HEEL), ball: at(BALL) }; };

const KEYS = 32;
/** Metres a second the feet travel under the body in one second of the clip. */
export const STRIDE = (() => { const a = sole(0.12).ball[0], b = sole(0.36).ball[0]; return (a - b) / 0.24; })();
const FLOOR = THIGH[1] + SHIN[1] + BALL[1];

export const walkClip = (hips: [number, number, number]) => {
  const tracks: Record<string, { time: number; values: number[] }[]> = {}, lift: { time: number; values: number[] }[] = [];
  const key = (node: string, time: number, x: number, y = 0, z = 0) => (tracks[node] ??= []).push({ time, values: [...euler(x * R, y * R, z * R)] });
  for (let k = 0; k <= KEYS; k++) {
    const p = k / KEYS, w = p * Math.PI * 2, L = leg(p), Q = leg(p + 0.5), swing = Math.cos(w);
    const low = Math.min(...[p, p + 0.5].flatMap((q) => { const s = sole(q % 1); return [s.heel[1], s.ball[1]]; }));
    lift.push({ time: p, values: [hips[0] + 0.018 * Math.sin(w), hips[1] + FLOOR - low - 0.004, hips[2]] });
    key("Hips", p, 0, -5 * swing, 0.0 + 2 * Math.sin(w));
    key("LeftUpLeg", p, L.hip, 4 * swing, -2 * Math.sin(w)); key("LeftLeg", p, L.knee); key("LeftFoot", p, L.ankle); key("LeftToeBase", p, L.toe);
    key("RightUpLeg", p, Q.hip, 4 * swing, -2 * Math.sin(w)); key("RightLeg", p, Q.knee); key("RightFoot", p, Q.ankle); key("RightToeBase", p, Q.toe);
    // Bent a little under the pack, the head held up.
    key("Spine", p, 5.5, 3 * swing, -1.2 * Math.sin(w)); key("Spine1", p, 4.5, 3.5 * swing, -0.8 * Math.sin(w)); key("Spine2", p, 2, 2.5 * swing);
    key("Neck", p, -3, -2 * swing); key("Head", p, -5 + 0.8 * Math.cos(2 * w), -2 * swing);
    key("RightArm", p, -4 - 17 * swing, 0, 29); key("RightForeArm", p, -22 - 8 * swing, 0, 14);
    key("LeftArm", p, -4 + 17 * swing, 0, -29); key("LeftForeArm", p, -22 + 8 * swing, 0, -14);
    for (const s of ["Left", "Right"]) for (const f of ["Index", "Middle", "Ring", "Pinky"]) for (const j of [1, 2, 3]) { const curl = 20, side = s === "Left" ? 1 : -1; key(`${s}Hand${f}${j}`, p, curl * 0.35, 0, -side * curl * 0.8); }
  }
  return {
    name: "walk",
    channels: [
      { node: "Hips", path: "translation" as const, interpolation: "linear" as const, keys: lift },
      ...Object.entries(tracks).map(([node, keys]) => ({ node, path: "rotation" as const, interpolation: "linear" as const, keys })),
    ],
  };
};
