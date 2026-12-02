import { file } from "@origingame/engine/author";

// Layered 2D twilight-indigo vigil ending stage (--form 2d).
export default file.scene({
  name: "Vigil Ending 2D",
  resources: {
    "og.Camera": {
      orthographic: true,
      height: 5.8,
      position: [0, 1.35, 8],
      quaternion: [0, 0, 0, 1],
    },
  },
  entities: [
    { name: "vigil-sky", components: { "og.Transform": { position: [0, 2.3, -3.5] }, "og.Sprite": { width: 28, height: 14, color: [0.06, 0.04, 0.13] } } },
    { name: "vigil-horizon", components: { "og.Transform": { position: [0, 0.95, -3.2] }, "og.Sprite": { width: 28, height: 3.6, color: [0.24, 0.15, 0.3] } } },
    { name: "vigil-aurora", components: { "og.Transform": { position: [0.4, 2.5, -3.0] }, "og.Sprite": { width: 12, height: 2.0, color: [0.32, 0.19, 0.38] } } },
    { name: "vigil-moon-halo", components: { "og.Transform": { position: [3.4, 2.8, -2.9] }, "og.Sprite": { width: 1.5, height: 1.5, color: [0.36, 0.24, 0.48] } } },
    { name: "vigil-moon", components: { "og.Transform": { position: [3.4, 2.8, -2.8] }, "og.Sprite": { width: 0.72, height: 0.72, color: [0.92, 0.84, 0.98] } } },
    { name: "vigil-arch-left", components: { "og.Transform": { position: [-2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.23, 0.19, 0.28] } } },
    { name: "vigil-arch-right", components: { "og.Transform": { position: [2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.23, 0.19, 0.28] } } },
    { name: "vigil-arch-lintel", components: { "og.Transform": { position: [0, 3.55, -1.55] }, "og.Sprite": { width: 5.8, height: 0.52, color: [0.3, 0.24, 0.35] } } },
    { name: "vigil-floor", components: { "og.Transform": { position: [0, -1.2, -0.6] }, "og.Sprite": { width: 24, height: 2.6, color: [0.1, 0.08, 0.14] } } },
    { name: "vigil-dais", components: { "og.Transform": { position: [0, 0.05, -0.3] }, "og.Sprite": { width: 6.2, height: 0.28, color: [0.19, 0.16, 0.24] } } },
    { name: "vigil-watcher-cloak", components: { "og.Transform": { position: [-1.15, 0.98, -0.15] }, "og.Sprite": { width: 0.76, height: 1.56, color: [0.15, 0.13, 0.24] } } },
    { name: "vigil-watcher-scarf", components: { "og.Transform": { position: [-1.15, 1.68, -0.1] }, "og.Sprite": { width: 0.56, height: 0.18, color: [0.82, 0.32, 0.24] } } },
    { name: "vigil-watcher-head", components: { "og.Transform": { position: [-1.15, 1.94, -0.1] }, "og.Sprite": { width: 0.36, height: 0.36, color: [0.46, 0.4, 0.42] } } },
    { name: "vigil-plinth", components: { "og.Transform": { position: [0.6, 0.58, 0] }, "og.Sprite": { width: 1.05, height: 0.86, color: [0.34, 0.28, 0.34] } } },
    { name: "vigil-lantern-base", components: { "og.Transform": { position: [0.6, 1.04, 0.05] }, "og.Sprite": { width: 0.68, height: 0.12, color: [0.78, 0.54, 0.28] } } },
    { name: "vigil-lantern-cap", components: { "og.Transform": { position: [0.6, 1.62, 0.05] }, "og.Sprite": { width: 0.72, height: 0.18, color: [0.78, 0.54, 0.28] } } },
    { name: "vigil-lantern-halo", components: { "og.Transform": { position: [0.6, 1.32, 0.08] }, "og.Sprite": { width: 1.6, height: 1.6, color: [0.68, 0.38, 0.18] } } },
    { name: "vigil-lantern-orb", components: { "og.Transform": { position: [0.6, 1.32, 0.15] }, "og.Sprite": { width: 0.48, height: 0.48, color: [1, 0.74, 0.36] } } },
  ],
});
