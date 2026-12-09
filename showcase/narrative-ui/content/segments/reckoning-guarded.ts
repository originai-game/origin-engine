import { file, ref } from "@origingame/engine/author";

// A held verdict beat: no camera track, so the testimony's shots own the camera here.
export default file.timeline({
  duration: 2.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/study") } }] },
    {
      kind: "caption",
      keys: [{ time: 0.08, value: { speaker: "Archivist Solen", text: "Solen locks the lectern clasp with a crisp click. \"You have your evidence, Inspector, yet you still mistake secrecy for guilt. The charter stays sealed.\"" } }],
      locales: {
        "ar": { keys: [{ time: 0.08, value: { speaker: "أمين الأرشيف سولين", text: "يغلق سولين قفل المنصة بنقرة حادة. «لديك أدلتك يا مفتش، لكنك ما زلت تخلط بين الكتمان والذنب. سيبقى الميثاق مختومًا.»" } }] },
        "zh-CN": { keys: [{ time: 0.08, value: { speaker: "档案官索伦", text: "索伦清脆地合上讲台锁扣。「你拿到了证据，督察，却依然把缄默当成罪行。宪章仍将保持封印。」" } }] },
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
