import { file, ref } from "@origingame/engine/author";

// The Rite of Storm: Mira calls the sky down onto the brazier; lightning
// strikes the Codex, the camera jolts and climbs, and the whole dais crackles
// blue-white against the clouds.
const fx = (time: number, effect: string, position: [number, number, number], scale = 1, seed = 1, rotation?: [number, number, number]) =>
  ({ time, value: { effect: ref(`base/vfx/${effect}`), position, scale, seed, ...(rotation ? { rotation } : {}) } });

export default file.timeline({
  duration: 10,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/dais") } }] },
    // Mira stands at the brazier's near side, facing it: the camera comes
    // round to her face across the fire.
    { kind: "transform", entity: "mira", keys: [{ time: 0, value: { position: [0.55, 0, 1.25], rotation: [0, -156, 0] } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [3.0, 1.6, 4.6], target: [0, 1.0, 0], fov: 38 } },
        { time: 2.2, value: { position: [3.2, 1.7, 2.2], target: [0, 1.1, 0], fov: 40 }, ease: "power2.inOut" },
        { time: 3.9, value: { position: [2.4, 1.5, -1.0], target: [0.3, 1.2, 0.6], fov: 38 }, ease: "power1.inOut" },
        { time: 5.5, value: { position: [-1.4, 1.5, -2.2], target: [0.2, 1.4, 0.4], fov: 44 }, ease: "power1.inOut" },
        { time: 9.0, value: { position: [-4.8, 3.6, 6.6], target: [0, 1.2, 0], fov: 42 }, ease: "power2.inOut" },
        { time: 10, value: { position: [-5.1, 3.9, 7.0], target: [0, 1.2, 0], fov: 42 } },
      ],
    },
    {
      kind: "animation",
      entity: "mira",
      model: ref("base/models/mira"),
      keys: [
        { time: 0, value: { clip: "Idle", loop: true } },
        { time: 0.8, value: { clip: "Charged_Spell_Cast", loop: false, blendIn: 0.3 } },
        { time: 6.2, value: { clip: "victory", loop: false, blendIn: 0.4 } },
      ],
    },
    {
      kind: "vfx",
      keys: [
        fx(0, "cinematic-realism/embers", [0, 0.82, 0], 0.5, 3),
        // The circle is drawn face-on (Effekseer's front view, its layers stacked
        // behind it): turned to lie on the dais, its deepest layer on the stone.
        fx(1.4, "effekseer-starter/magic_circle", [0.55, 0.26, 1.25], 0.9, 7, [-90, 0, 0]),
        fx(2.4, "effekseer-nextsoft01/MagicThunder", [0, 0.8, 0], 1.4, 11),
        fx(2.5, "effekseer-starter/electric_dust", [0, 1.2, 0], 1.2, 13),
        fx(3.6, "effekseer-nextsoft01/MagicThunder", [0.6, 0.02, -0.8], 1.2, 17),
        // The second bolt strikes the dais at Mira's feet (base/fx/strike sends `impact`).
        { time: 3.6, value: { effect: ref("base/fx/strike"), position: [0.6, 0.02, -0.8], scale: 1, seed: 37 } },
        // The Codex kindles: its pillar rises round the brazier (base/fx/kindle sends `kindled`).
        { time: 4.6, value: { effect: ref("base/fx/kindle"), position: [0, 0.02, 0], scale: 1, seed: 31 } },
        // The climax: the brazier keeps its spell through the pull-back.
        fx(5.6, "effekseer-nextsoft01/MagicThunder", [0, 0.8, 0], 1.5, 23),
        fx(6.6, "effekseer-starter/electric_dust", [0, 1.2, 0], 1.3, 29),
      ],
    },
    {
      kind: "light",
      entity: "brazier-light",
      keys: [
        { time: 0, value: { color: [1, 0.55, 0.25], intensity: 2.2 } },
        { time: 2.4, value: { color: [1, 0.55, 0.25], intensity: 2.2 } },
        { time: 3.0, value: { color: [0.55, 0.7, 1], intensity: 45 }, ease: "power2.out" },
        { time: 10, value: { color: [0.6, 0.72, 1], intensity: 18 }, ease: "power1.inOut" },
      ],
    },
    {
      kind: "post",
      keys: [
        { time: 0, value: { flash: 0, saturation: 0 } },
        { time: 2.45, value: { flash: 0.45, saturation: 0 }, ease: "power2.out" },
        { time: 2.95, value: { flash: 0, saturation: -0.1 }, ease: "power2.out" },
      ],
    },
    { kind: "music", keys: [{ time: 0, value: { sound: ref("base/music/rite"), fadeIn: 0.5, volume: 0.85 } }] },
    {
      kind: "audio",
      keys: [
        { time: 1.4, value: { sound: ref("base/sfx/summon"), volume: 0.8 } },
        { time: 2.4, value: { sound: ref("base/sfx/thunder"), volume: 1 } },
      ],
    },
    { kind: "transition", keys: [{ time: 9.2, value: { kind: "fade", mode: "out", duration: 0.8, color: [0.85, 0.9, 1] } }] },
    { kind: "marker", keys: [{ time: 10, value: { name: "flow.cut" } }] },
  ],
});
