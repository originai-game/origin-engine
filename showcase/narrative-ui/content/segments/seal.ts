import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 2.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/study") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [0.2, 1.9, 3.6], target: [0, 1.2, -0.6], fov: 42 } },
        { time: 1.2, value: { position: [1.5, 1.85, 2.2], target: [2.4, 1.4, -2.0], fov: 38 }, ease: "power2.inOut" },
      ],
    },
    {
      kind: "marker",
      keys: [
        { time: 0.05, value: { name: "flow.open" } },
        { time: 0.15, value: { name: "flow.hold" } },
      ],
    },
  ],
});
