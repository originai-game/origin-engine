import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Runner Side-2D Course",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.62, 0] } } },

    // Track decks with two jumpable pit gaps (x=26..29.2 and x=48..51.2).
    { name: "deck-0", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [0, -0.35, 0] } } },
    { name: "deck-1", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [12, -0.35, 0] } } },
    { name: "deck-2", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [20, -0.35, 0] } } },
    { name: "deck-3", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [35.2, -0.35, 0] } } },
    { name: "deck-4", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [42.0, -0.35, 0] } } },
    { name: "deck-5", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [57.2, -0.35, 0] } } },
    { name: "deck-6", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [69.2, -0.35, 0] } } },

    // Opening coin row.
    { name: "coin-0", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [5, 0.65, 0] } } },
    { name: "coin-1", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [7, 0.65, 0] } } },
    { name: "coin-2", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [9, 0.65, 0] } } },

    // Section 1: low hurdle with jump-arc coin.
    { name: "hazard-hurdle-0", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [14, 0.34, 0] } } },
    { name: "coin-3", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [14, 1.95, 0] } } },

    // Shield pickup before Pit Gap 1.
    { name: "shield-0", prefab: ref("base/kit/shield"), components: { "og.Transform": { position: [20, 0.68, 0] } } },

    // Pit Gap 1 arc coin + landing energy orb.
    { name: "coin-4", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [27.6, 1.95, 0] } } },
    { name: "energy-0", prefab: ref("base/kit/energy"), components: { "og.Transform": { position: [30.8, 0.72, 0] } } },

    // Section 2: overhead beam (slide under!) with low coin.
    { name: "hazard-beam-0", prefab: ref("base/kit/beam"), components: { "og.Transform": { position: [35, 1.32, 0] } } },
    { name: "coin-5", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [35, 0.42, 0] } } },

    // Section 3: low hurdle with double-jump bonus coin.
    { name: "hazard-hurdle-1", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [41.5, 0.34, 0] } } },
    { name: "coin-6", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [41.5, 2.75, 0] } } },

    // Pit Gap 2 arc coin.
    { name: "coin-7", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [49.6, 1.95, 0] } } },

    // Section 4: second overhead beam + energy orb.
    { name: "hazard-beam-1", prefab: ref("base/kit/beam"), components: { "og.Transform": { position: [55.5, 1.32, 0] } } },
    { name: "coin-8", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [55.5, 0.42, 0] } } },
    { name: "energy-1", prefab: ref("base/kit/energy"), components: { "og.Transform": { position: [59.0, 0.72, 0] } } },

    // Final hurdle before finish gate.
    { name: "hazard-hurdle-2", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [63, 0.34, 0] } } },
    { name: "coin-9", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [63, 1.95, 0] } } },

    // Finish gate at 68m.
    { name: "finish", prefab: ref("base/kit/finish"), components: { "og.Transform": { position: [68, 1.7, 0] } } },
  ],
});
