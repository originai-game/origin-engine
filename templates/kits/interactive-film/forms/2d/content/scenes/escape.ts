import { file } from "@origingame/engine/author";

// Layered 2D moonlit mist departure ending stage (--form 2d).
export default file.scene({
  name: "Escape Ending 2D",
  resources: {
    "og.Camera": {
      orthographic: true,
      height: 5.8,
      position: [0, 1.35, 8],
      quaternion: [0, 0, 0, 1],
    },
  },
  entities: [
    { name: "escape-sky", components: { "og.Transform": { position: [0, 2.3, -3.5] }, "og.Sprite": { width: 28, height: 14, color: [0.04, 0.07, 0.14] } } },
    { name: "escape-horizon", components: { "og.Transform": { position: [0, 0.8, -3.2] }, "og.Sprite": { width: 28, height: 4.0, color: [0.14, 0.22, 0.31] } } },
    { name: "escape-moon-halo", components: { "og.Transform": { position: [-3.5, 2.9, -2.9] }, "og.Sprite": { width: 1.85, height: 1.85, color: [0.24, 0.36, 0.52] } } },
    { name: "escape-moon-disc", components: { "og.Transform": { position: [-3.5, 2.9, -2.8] }, "og.Sprite": { width: 0.98, height: 0.98, color: [0.88, 0.94, 1] } } },
    { name: "escape-arch-left", components: { "og.Transform": { position: [-2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.18, 0.22, 0.28] } } },
    { name: "escape-arch-right", components: { "og.Transform": { position: [2.2, 1.65, -1.6] }, "og.Sprite": { width: 0.78, height: 3.5, color: [0.18, 0.22, 0.28] } } },
    { name: "escape-arch-lintel", components: { "og.Transform": { position: [0, 3.55, -1.55] }, "og.Sprite": { width: 5.8, height: 0.52, color: [0.22, 0.27, 0.34] } } },
    { name: "escape-floor", components: { "og.Transform": { position: [0, -1.2, -0.6] }, "og.Sprite": { width: 24, height: 2.6, color: [0.09, 0.12, 0.17] } } },
    { name: "escape-dais", components: { "og.Transform": { position: [0, 0.05, -0.3] }, "og.Sprite": { width: 6.2, height: 0.28, color: [0.16, 0.2, 0.26] } } },
    { name: "escape-plinth", components: { "og.Transform": { position: [0.6, 0.58, 0] }, "og.Sprite": { width: 1.05, height: 0.86, color: [0.24, 0.28, 0.34] } } },
    { name: "escape-lantern-halo", components: { "og.Transform": { position: [0.6, 1.32, 0.08] }, "og.Sprite": { width: 0.9, height: 0.9, color: [0.35, 0.28, 0.18] } } },
    { name: "escape-lantern-orb", components: { "og.Transform": { position: [0.6, 1.32, 0.15] }, "og.Sprite": { width: 0.34, height: 0.34, color: [0.92, 0.72, 0.42] } } },
  ],
});
