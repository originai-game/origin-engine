import { file, ref } from "@origingame/engine/author";

// A held beat of the study: the camera eases in while its caption speaks, then the choices wait.
export default file.timeline({
  duration: 2.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/study") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [0.2, 1.9, 3.6], target: [0, 1.2, -0.6], fov: 42 } },
        { time: 1.2, value: { position: [-0.9, 1.75, 1.9], target: [0.0, 1.12, -0.45], fov: 36 }, ease: "power2.inOut" },
      ],
    },
    {
      kind: "caption",
      keys: [{ time: 0.08, value: { speaker: "Case Notes", text: "Fresh amber ink smudges the folio margin, revealing a folded cipher strip tucked beside the catalog index. Solen watches your hands without blinking." } }],
      locales: {
        "ar": { keys: [{ time: 0.08, value: { speaker: "ملاحظات القضية", text: "بقع حبر كهرماني حديث تلطّخ هامش السجل، وتكشف شريط شيفرة مطويًا بجانب الفهرس. يراقب سولين يديك دون أن يرمش." } }] },
        "zh-CN": { keys: [{ time: 0.08, value: { speaker: "案卷记录", text: "崭新的琥珀墨迹沾染在书页边缘，露出一枚夹在目录索引旁的折叠密文条。索伦目不转睛地注视着你的手。" } }] },
      },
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
