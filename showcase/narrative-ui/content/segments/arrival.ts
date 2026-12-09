import { file, ref } from "@origingame/engine/author";

// A held beat of the study: the camera eases in while its caption speaks, then the choices wait.
export default file.timeline({
  duration: 2.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/study") } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [0.4, 2.1, 4.4], target: [0, 1.25, -0.6], fov: 44 } },
        { time: 1.5, value: { position: [0.2, 1.9, 3.6], target: [0, 1.2, -0.6], fov: 42 }, ease: "power2.inOut" },
      ],
    },
    {
      kind: "caption",
      keys: [{ time: 0.08, value: { speaker: "Archivist Solen", text: "The brass lamp hums over an open ledger. Archivist Solen closes the vault curtain as you step inside: \"Two pages vanished before midnight, Inspector. Decide where you look first.\"" } }],
      locales: {
        "ar": { keys: [{ time: 0.08, value: { speaker: "أمين الأرشيف سولين", text: "يهمس المصباح النحاسي فوق سجل مفتوح. يغلق سولين ستار الخزينة عند دخولك: «اختفت صفحتان قبل منتصف الليل يا مفتش. قرر من أين تبدأ البحث.»" } }] },
        "zh-CN": { keys: [{ time: 0.08, value: { speaker: "档案官索伦", text: "黄铜台灯在摊开的账簿上轻轻作响。你踏入书房时，档案官索伦拉上了密库帷幕：「午夜前有两页散佚了，督察。决定你先从哪里查起吧。」" } }] },
      },
    },
    { kind: "hotspot", keys: [{ time: 0.05, value: { id: "lamp", kind: "inspect", label: "study.inspect.lamp", shape: "circle", rect: [0.52, 0.38, 0.1, 0.16] } }] },
    {
      kind: "marker",
      keys: [
        { time: 0.05, value: { name: "flow.open" } },
        { time: 0.15, value: { name: "flow.hold" } },
      ],
    },
  ],
});
