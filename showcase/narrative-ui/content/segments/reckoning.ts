import { file, ref } from "@origingame/engine/author";

export default file.timeline({
  duration: 2.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/study") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [-0.6, 2.0, 3.4], target: [0.2, 1.25, -0.8], fov: 42 } },
        { time: 1.4, value: { position: [0.0, 2.2, 4.6], target: [0.0, 1.25, -0.8], fov: 46 }, ease: "power2.inOut" },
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
