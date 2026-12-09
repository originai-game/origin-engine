import { file, ref } from "@origingame/engine/author";

// The reliquary opens once the verdict is heard: it rises from the desk, turns to the light and the lamp swells.
export default file.timeline({
  duration: 3.0,
  tracks: [
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [-0.2, 1.6, 1.4], target: [-0.58, 1.0, -0.58], fov: 40 } },
        { time: 2.6, value: { position: [-0.9, 1.35, 0.6], target: [-0.58, 1.1, -0.58], fov: 32 }, ease: "power2.inOut" },
      ],
    },
    {
      kind: "transform",
      entity: "vault-reliquary",
      keys: [
        { time: 0, value: { position: [-0.58, 0.88, -0.58], rotation: [0, 27.5, 0] } },
        { time: 1.6, value: { position: [-0.58, 1.02, -0.58], rotation: [0, 117.5, 0] }, ease: "power2.out" },
        { time: 3.0, value: { position: [-0.58, 0.88, -0.58], rotation: [0, 207.5, 0] }, ease: "power2.inOut" },
      ],
    },
    {
      kind: "light",
      entity: "desk-lamp-light",
      keys: [
        { time: 0, value: { intensity: 9 } },
        { time: 1.4, value: { intensity: 22, color: [1.0, 0.7, 0.36] }, ease: "power1.out" },
        { time: 3.0, value: { intensity: 9 }, ease: "power1.in" },
      ],
    },
    { kind: "audio", keys: [{ time: 0.3, value: { sound: ref("base/audio/reliquary-chime"), bus: "sfx", volume: 0.8 } }] },
    {
      kind: "caption",
      keys: [{ time: 0.2, value: { speaker: "Case Notes", text: "The reliquary's clasp gives way; inside, the charter's seal is still warm.", end: 2.8 } }],
      locales: {
        "ar": { keys: [{ time: 0.2, value: { speaker: "ملاحظات القضية", text: "ينفتح مشبك الذخيرة؛ وفي داخلها ما زال ختم الميثاق دافئًا.", end: 2.8 } }] },
        "zh-CN": { keys: [{ time: 0.2, value: { speaker: "案卷记录", text: "圣物匣的搭扣松开了；匣中宪章的封印依然温热。", end: 2.8 } }] },
      },
    },
    { kind: "marker", keys: [{ time: 1.6, value: { name: "reliquary.open" } }] },
  ],
});
