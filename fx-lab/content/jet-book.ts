import { file, ref } from "@origingame/engine/author";
// Two drawings to a row, six rows; the hand is 1.3 of 9 m in.
const w = 1024, h = 512;
export default file.flipbook({ texture: ref("base/jet-sheet"), pivot: [1.3 / 9, 0.5], filter: "linear", conform: { kind: "off" },
  frames: Array.from({ length: 12 }, (_, i) => ({ name: `${i}`, rect: [(i % 2) * w, Math.floor(i / 2) * h, w, h] as [number, number, number, number] })),
  clips: [{ name: "play", mode: "loop", frames: Array.from({ length: 12 }, (_, i) => `${i}`), fps: 15 }] });
