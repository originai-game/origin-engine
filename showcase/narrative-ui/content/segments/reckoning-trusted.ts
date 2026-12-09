import { file, ref } from "@origingame/engine/author";

// A held verdict beat: no camera track, so the testimony's shots own the camera here.
export default file.timeline({
  duration: 2.0,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/study") } }] },
    {
      kind: "caption",
      keys: [{ time: 0.08, value: { speaker: "Archivist Solen", text: "Solen exhales and sets the spare brass key beside the illuminated codex. \"You earned the truth. The missing pages were hidden to protect the vault's founding charter.\"" } }],
      locales: {
        "ar": { keys: [{ time: 0.08, value: { speaker: "أمين الأرشيف سولين", text: "يزفر سولين ويضع المفتاح النحاسي الاحتياطي بجانب المخطوطة المضيئة. «لقد كسبت الحقيقة. أُخفيت الصفحات لحماية ميثاق تأسيس الخزينة.»" } }] },
        "zh-CN": { keys: [{ time: 0.08, value: { speaker: "档案官索伦", text: "索伦长舒一口气，将备用黄铜钥匙放在发光典籍旁。「你赢得了真相。失踪的书页是被藏起来的，只为守护密库的立馆宪章。」" } }] },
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
