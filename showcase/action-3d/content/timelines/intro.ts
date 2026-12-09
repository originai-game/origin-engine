import { file, ref } from "@origingame/engine/author";

// The duel's opening: the camera sweeps from the Ash Gate over the dormant
// revenant down behind the knight while the keep's warning is spoken; the
// `wake` marker hands the fight to the player (src/intro.ts).
export default file.timeline({
  name: "Intro",
  duration: 5.5,
  paths: { sweep: { kind: "catmullRom", points: [[0, 4.6, -9.5], [-4.5, 3.4, -4], [-3, 2.6, 3.5], [0.9, 2.3, 7.6]] } },
  tracks: [
    {
      kind: "camera",
      rail: "sweep",
      keys: [
        { time: 0, value: { at: 0, target: [0, 1.6, -2], fov: 48 } },
        { time: 3, ease: "power1.inOut", value: { at: 0.6, target: [0, 1.4, -1], fov: 50 } },
        { time: 5.5, ease: "power2.out", value: { at: 1, target: [0, 1.4, 0.5], fov: 55 } },
      ],
    },
    {
      kind: "caption",
      keys: [
        { time: 0.4, value: { speaker: "The Keep", text: "The Ash Gate is sealed, and its warden does not sleep.", end: 2.8 } },
        { time: 3, value: { speaker: "The Keep", text: "Break the revenant, and the gate is yours.", end: 5.3 } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.4, value: { speaker: "要塞", text: "灰烬之门已被封印，它的守卫从不沉睡。", end: 2.8 } },
            { time: 3, value: { speaker: "要塞", text: "击溃亡魂，此门便归你所有。", end: 5.3 } },
          ],
        },
      },
    },
    { kind: "audio", keys: [{ time: 2.2, value: { sound: ref("base/sounds/revenant-growl"), volume: 0.7 } }] },
    { kind: "transition", keys: [{ time: 0, value: { kind: "fade", mode: "in", duration: 0.8 } }] },
    { kind: "marker", keys: [{ time: 5.2, value: { name: "wake" } }] },
  ],
});
