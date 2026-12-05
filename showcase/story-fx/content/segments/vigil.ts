import { file, ref } from "@origingame/engine/author";

// The vigil: the camera cranes down from the night sky onto the dais, where
// Mira waits by the guttering brazier, and settles on a two-shot for the
// conversation with Orin. It holds there (flow.hold) until she picks a rite.
export default file.timeline({
  duration: 8,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/dais") } }] },
    // Mira stands at the brazier's near side, facing it: the camera finds the
    // fire over her shoulder.
    { kind: "transform", entity: "mira", keys: [{ time: 0, value: { position: [0.55, 0, 1.25], rotation: [0, -156, 0] } }] },
    {
      kind: "camera",
      keys: [
        { time: 0, value: { position: [-3.2, 6.5, 10.5], target: [0, 0.6, 0], fov: 42 } },
        { time: 3.2, value: { position: [-2.4, 2.6, 6.2], target: [0, 0.9, 0.4], fov: 38 }, ease: "power2.inOut" },
        { time: 6.0, value: { position: [1.95, 1.6, 3.15], target: [0.1, 1.2, 0.35], fov: 36, focusOn: "mira" }, ease: "power2.inOut" },
        { time: 8.0, value: { position: [1.8, 1.55, 2.95], target: [0.05, 1.2, 0.3], fov: 35, focusOn: "mira" }, ease: "power1.inOut" },
      ],
    },
    {
      kind: "animation",
      entity: "mira",
      model: ref("base/models/mira"),
      keys: [
        { time: 0, value: { clip: "Long_Breathe_and_Look_Around", loop: true } },
        { time: 6.0, value: { clip: "Idle", loop: true, blendIn: 0.6 } },
      ],
    },
    {
      kind: "vfx",
      keys: [
        { time: 0, value: { effect: ref("base/vfx/cinematic-realism/embers"), position: [0, 0.82, 0], scale: 0.5, seed: 3 } },
        { time: 0.2, value: { effect: ref("base/vfx/cinematic-realism/electric-sparks"), position: [0, 1.4, 0], scale: 0.6, seed: 5 } },
      ],
    },
    {
      kind: "light",
      entity: "brazier-light",
      keys: [
        { time: 0, value: { color: [1, 0.55, 0.25], intensity: 5 } },
        { time: 2.0, value: { color: [1, 0.55, 0.25], intensity: 2.5 }, ease: "power1.inOut" },
        { time: 4.0, value: { color: [1, 0.55, 0.25], intensity: 4.5 }, ease: "power1.inOut" },
        { time: 6.0, value: { color: [1, 0.55, 0.25], intensity: 2.2 }, ease: "power1.inOut" },
      ],
    },
    { kind: "music", keys: [{ time: 0, value: { sound: ref("base/music/archive"), fadeIn: 2, loop: true, volume: 0.6 } }] },
    { kind: "audio", keys: [{ time: 1.0, value: { sound: ref("base/sfx/gutter"), volume: 0.7 } }] },
    { kind: "transition", keys: [{ time: 0, value: { kind: "fade", mode: "in", duration: 1.0, color: [0, 0, 0] } }] },
    { kind: "marker", keys: [{ time: 6.0, value: { name: "flow.open" } }, { time: 6.4, value: { name: "flow.hold" } }] },
  ],
});
