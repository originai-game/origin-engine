import { file } from "@origingame/engine/author";

// Layered 2D moonlit courtyard live stage (overrides 3D scene for --form 2d).
export default file.scene({
  name: "Courtyard 2D",
  resources: {
    "og.Camera": {
      orthographic: true,
      height: 5.8,
      position: [0, 1.35, 8],
      quaternion: [0, 0, 0, 1],
    },
  },
  entities: [
    { name: "sky-night", components: { "og.Transform": { position: [0, 2.2, -3.5] }, "og.Sprite": { width: 28, height: 14, color: [0.03, 0.05, 0.11] } } },
    { name: "horizon-band", components: { "og.Transform": { position: [0, 0.9, -3.2] }, "og.Sprite": { width: 28, height: 3.2, color: [0.07, 0.1, 0.18] } } },
    { name: "moon-halo", components: { "og.Transform": { position: [-3.7, 2.9, -2.9] }, "og.Sprite": { width: 1.5, height: 1.5, color: [0.18, 0.26, 0.42] } } },
    { name: "moon-disc", components: { "og.Transform": { position: [-3.7, 2.9, -2.8] }, "og.Sprite": { width: 0.85, height: 0.85, color: [0.84, 0.9, 1] } } },
    { name: "distant-wall", components: { "og.Transform": { position: [0, 0.6, -2.4] }, "og.Sprite": { width: 18, height: 2.2, color: [0.08, 0.1, 0.15] } } },
    { name: "arch-left", components: { "og.Transform": { position: [-2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.24, 0.23, 0.25] } } },
    { name: "arch-right", components: { "og.Transform": { position: [2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.24, 0.23, 0.25] } } },
    { name: "arch-lintel", components: { "og.Transform": { position: [0, 3.55, -1.55] }, "og.Sprite": { width: 5.8, height: 0.52, color: [0.3, 0.28, 0.27] } } },
    { name: "courtyard-floor", components: { "og.Transform": { position: [0, -1.2, -0.6] }, "og.Sprite": { width: 24, height: 2.6, color: [0.1, 0.1, 0.13] } } },
    { name: "dais", components: { "og.Transform": { position: [0, 0.05, -0.3] }, "og.Sprite": { width: 6.2, height: 0.28, color: [0.18, 0.17, 0.2] } } },
    { name: "watcher-cloak", components: { "og.Transform": { position: [-1.15, 0.98, -0.15] }, "og.Sprite": { width: 0.76, height: 1.56, color: [0.13, 0.16, 0.24] } } },
    { name: "watcher-scarf", components: { "og.Transform": { position: [-1.15, 1.68, -0.1] }, "og.Sprite": { width: 0.56, height: 0.18, color: [0.72, 0.26, 0.2] } } },
    { name: "watcher-head", components: { "og.Transform": { position: [-1.15, 1.94, -0.1] }, "og.Sprite": { width: 0.36, height: 0.36, color: [0.42, 0.39, 0.36] } } },
    { name: "plinth", components: { "og.Transform": { position: [0.6, 0.58, 0] }, "og.Sprite": { width: 1.05, height: 0.86, color: [0.34, 0.31, 0.28] } } },
    { name: "lantern-base", components: { "og.Transform": { position: [0.6, 1.04, 0.05] }, "og.Sprite": { width: 0.68, height: 0.12, color: [0.76, 0.58, 0.28] } } },
    { name: "lantern-cap", components: { "og.Transform": { position: [0.6, 1.62, 0.05] }, "og.Sprite": { width: 0.72, height: 0.18, color: [0.76, 0.58, 0.28] } } },
    { name: "lantern-halo", components: { "og.Transform": { position: [0.6, 1.32, 0.08] }, "og.Sprite": { width: 1.35, height: 1.35, color: [0.55, 0.36, 0.14] } } },
    { name: "lantern-orb", components: { "og.Transform": { position: [0.6, 1.32, 0.15] }, "og.Sprite": { width: 0.44, height: 0.44, color: [1, 0.84, 0.44] } } },
  ],
});
