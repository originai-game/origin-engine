import { file, ref } from "@origingame/engine/author";

// The Archive of Spells: with the Codex alight, its volumes open one by one on
// the dais. The gallery (src/gallery.ts) turns the pages and frames each
// spell; the segment holds until the reader closes the Archive.
export default file.timeline({
  duration: 2,
  tracks: [
    { kind: "scene", keys: [{ time: 0, value: { scene: ref("base/scenes/dais") } }] },
    // Mira steps aside to watch the volumes open, the brazier now alight.
    { kind: "transform", entity: "mira", keys: [{ time: 0, value: { position: [-1.1, 0, 0.75], rotation: [0, 90, 0] } }] },
    { kind: "animation", entity: "mira", model: ref("base/models/mira"), keys: [{ time: 0, value: { clip: "Idle", loop: true } }] },
    { kind: "light", entity: "brazier-light", keys: [{ time: 0, value: { color: [1, 0.58, 0.28], intensity: 5 } }] },
    // The kindled flame flares as the Archive opens and burns on (the campfire loops).
    { kind: "vfx", keys: [
      { time: 0, value: { effect: ref("base/vfx/cinematic-realism/fire-large"), position: [0, 0.8, 0], scale: 0.25, seed: 2 } },
      { time: 0, value: { effect: ref("base/vfx/cinematic-realism/campfire"), position: [0, 0.78, 0], scale: 0.6, seed: 5 } },
    ] },
    { kind: "music", keys: [{ time: 0, value: { sound: ref("base/music/archive"), fadeIn: 1.5, loop: true, volume: 0.55 } }] },
    { kind: "audio", keys: [{ time: 0.3, value: { sound: ref("base/sfx/page"), volume: 0.8 } }] },
    { kind: "transition", keys: [{ time: 0, value: { kind: "fade", mode: "in", duration: 0.6, color: [0, 0, 0] } }] },
    { kind: "marker", keys: [{ time: 0.5, value: { name: "flow.open" } }, { time: 1.0, value: { name: "flow.hold" } }] },
  ],
});
