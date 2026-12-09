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
        { time: 1.2, value: { position: [1.5, 1.85, 2.2], target: [2.4, 1.4, -2.0], fov: 38 }, ease: "power2.inOut" },
      ],
    },
    {
      kind: "caption",
      keys: [{ time: 0.08, value: { speaker: "Archivist Solen", text: "Warm wax still clings to the alcove latch, stamped twice with a worn crescent ring. Solen's voice drops: \"No outsider crossed this threshold tonight.\"" } }],
      locales: {
        "ar": { keys: [{ time: 0.08, value: { speaker: "أمين الأرشيف سولين", text: "ما زال الشمع الدافئ عالقًا بمزلاج المقصورة، مختومًا مرتين بخاتم هلالي قديم. يخفض سولين صوته: «لم يعبر غريب هذه العتبة الليلة.»" } }] },
        "zh-CN": { keys: [{ time: 0.08, value: { speaker: "档案官索伦", text: "温热的火漆仍黏附在壁龛门闩上，留有两道磨损的新月印章压痕。索伦压低声音：「今晚没有外人越过这道门槛。」" } }] },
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
