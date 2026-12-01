import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Runner 3-Lane Course",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [0.98, 0.98, 1.0], intensity: 1.55 },
      },
    },
    { name: "track", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [0, 0, 0] } } },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.62, 0] } } },

    // Opening coin line in the center lane.
    { name: "coin-0", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, 0.65, -5] } } },
    { name: "coin-1", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, 0.65, -7] } } },
    { name: "coin-2", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, 0.65, -9] } } },

    // Section 1: center low hurdle with jump-arc coin.
    { name: "hazard-hurdle-0", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [0, 0.34, -14] } } },
    { name: "coin-3", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, 1.65, -14] } } },

    // Shield pickup on the center lane.
    { name: "shield-0", prefab: ref("base/kit/shield"), components: { "og.Transform": { position: [0, 0.72, -20] } } },

    // Section 2: tall barriers in center and right lanes; left lane carries coin + energy orb.
    { name: "hazard-barrier-0", prefab: ref("base/kit/barrier"), components: { "og.Transform": { position: [0, 0.825, -26] } } },
    { name: "hazard-barrier-1", prefab: ref("base/kit/barrier"), components: { "og.Transform": { position: [2.4, 0.825, -26] } } },
    { name: "coin-4", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [-2.4, 0.65, -24.5] } } },
    { name: "energy-0", prefab: ref("base/kit/energy"), components: { "og.Transform": { position: [-2.4, 0.72, -27.5] } } },

    // Section 3: overhead slide gate across all three lanes with low bonus coins.
    { name: "hazard-beam-0", prefab: ref("base/kit/beam"), components: { "og.Transform": { position: [0, 0, -34] } } },
    { name: "coin-5", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [-2.4, 0.42, -34] } } },
    { name: "coin-6", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, 0.42, -34] } } },

    // Section 4: tall barriers in left and center lanes; right lane open with coins.
    { name: "hazard-barrier-2", prefab: ref("base/kit/barrier"), components: { "og.Transform": { position: [-2.4, 0.825, -42] } } },
    { name: "hazard-barrier-3", prefab: ref("base/kit/barrier"), components: { "og.Transform": { position: [0, 0.825, -42] } } },
    { name: "coin-7", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [2.4, 0.65, -40.5] } } },
    { name: "coin-8", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [2.4, 0.65, -43] } } },

    // Section 5: full-width low hurdles with jump-arc coins.
    { name: "hazard-hurdle-1", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [-2.4, 0.34, -50] } } },
    { name: "hazard-hurdle-2", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [0, 0.34, -50] } } },
    { name: "hazard-hurdle-3", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [2.4, 0.34, -50] } } },
    { name: "coin-9", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [2.4, 1.65, -50] } } },
    { name: "coin-10", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0, 1.65, -50] } } },

    // Final sprint alley with side barriers, center energy orb, and final hurdle.
    { name: "hazard-barrier-4", prefab: ref("base/kit/barrier"), components: { "og.Transform": { position: [-2.4, 0.825, -57] } } },
    { name: "hazard-barrier-5", prefab: ref("base/kit/barrier"), components: { "og.Transform": { position: [2.4, 0.825, -57] } } },
    { name: "energy-1", prefab: ref("base/kit/energy"), components: { "og.Transform": { position: [0, 0.72, -57] } } },
    { name: "hazard-hurdle-4", prefab: ref("base/kit/hurdle"), components: { "og.Transform": { position: [0, 0.34, -62] } } },

    // Finish gate at 68m.
    { name: "finish", prefab: ref("base/kit/finish"), components: { "og.Transform": { position: [0, 0, -68] } } },
  ],
});
