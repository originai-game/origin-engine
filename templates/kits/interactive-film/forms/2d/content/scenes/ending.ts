import { file } from "@origingame/engine/author";

// Layered 2D golden dawn sanctuary revelation ending stage (--form 2d).
export default file.scene({
  name: "Truth Ending 2D",
  resources: {
    "og.Camera": {
      orthographic: true,
      height: 5.8,
      position: [0, 1.35, 8],
      quaternion: [0, 0, 0, 1],
    },
  },
  entities: [
    { name: "truth-sky", components: { "og.Transform": { position: [0, 2.3, -3.5] }, "og.Sprite": { width: 28, height: 14, color: [0.09, 0.11, 0.22] } } },
    { name: "truth-horizon", components: { "og.Transform": { position: [0, 0.9, -3.2] }, "og.Sprite": { width: 28, height: 3.8, color: [0.52, 0.3, 0.16] } } },
    { name: "truth-glow", components: { "og.Transform": { position: [0.6, 1.6, -2.9] }, "og.Sprite": { width: 5.5, height: 4.0, color: [0.76, 0.48, 0.2] } } },
    { name: "truth-arch-left", components: { "og.Transform": { position: [-2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.34, 0.29, 0.25] } } },
    { name: "truth-arch-right", components: { "og.Transform": { position: [2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.34, 0.29, 0.25] } } },
    { name: "truth-arch-lintel", components: { "og.Transform": { position: [0, 3.55, -1.55] }, "og.Sprite": { width: 5.8, height: 0.52, color: [0.42, 0.35, 0.28] } } },
    { name: "truth-floor", components: { "og.Transform": { position: [0, -1.2, -0.6] }, "og.Sprite": { width: 24, height: 2.6, color: [0.16, 0.13, 0.12] } } },
    { name: "truth-dais", components: { "og.Transform": { position: [0, 0.05, -0.3] }, "og.Sprite": { width: 6.2, height: 0.28, color: [0.26, 0.22, 0.19] } } },
    { name: "truth-watcher-cloak", components: { "og.Transform": { position: [-1.15, 0.98, -0.15] }, "og.Sprite": { width: 0.76, height: 1.56, color: [0.19, 0.2, 0.27] } } },
    { name: "truth-watcher-scarf", components: { "og.Transform": { position: [-1.15, 1.68, -0.1] }, "og.Sprite": { width: 0.56, height: 0.18, color: [0.85, 0.34, 0.22] } } },
    { name: "truth-watcher-head", components: { "og.Transform": { position: [-1.15, 1.94, -0.1] }, "og.Sprite": { width: 0.36, height: 0.36, color: [0.56, 0.49, 0.42] } } },
    { name: "truth-plinth", components: { "og.Transform": { position: [0.6, 0.58, 0] }, "og.Sprite": { width: 1.05, height: 0.86, color: [0.44, 0.38, 0.31] } } },
    { name: "truth-lantern-base", components: { "og.Transform": { position: [0.6, 1.04, 0.05] }, "og.Sprite": { width: 0.68, height: 0.12, color: [0.88, 0.68, 0.3] } } },
    { name: "truth-lantern-cap", components: { "og.Transform": { position: [0.6, 1.62, 0.05] }, "og.Sprite": { width: 0.72, height: 0.18, color: [0.88, 0.68, 0.3] } } },
    { name: "truth-lantern-halo", components: { "og.Transform": { position: [0.6, 1.32, 0.08] }, "og.Sprite": { width: 2.0, height: 2.0, color: [0.86, 0.62, 0.24] } } },
    { name: "truth-lantern-orb", components: { "og.Transform": { position: [0.6, 1.32, 0.15] }, "og.Sprite": { width: 0.58, height: 0.58, color: [1, 0.94, 0.62] } } },
  ],
});
