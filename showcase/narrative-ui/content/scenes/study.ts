import { file } from "@origingame/engine/author";

// Atmospheric lighting rig for the Archivist's Study. The procedural wood, stone,
// desk, bookshelves, lectern, and glowing codex geometry are built in src/study.ts.
export default file.scene({
  name: "Archivist Study",
  resources: {
    "og.RenderSettings": { autoExposure: false, exposure: 1.0, bloom: true, bloomThreshold: 1.45, bloomIntensity: 0.14 },
  },
  entities: [
    {
      name: "study-lamp",
      components: {
        "og.Transform": { position: [0.6, 1.85, -0.3] },
        "og.PointLight": { color: [1.0, 0.72, 0.36], intensity: 8.5, distance: 11, radius: 0.14, castShadow: true },
      },
    },
    {
      name: "study-moon-fill",
      components: {
        "og.Transform": { position: [-3.4, 2.8, -1.6] },
        "og.PointLight": { color: [0.46, 0.64, 1.0], intensity: 8.5, distance: 12, radius: 0.35 },
      },
    },
    {
      name: "study-vault-glow",
      components: {
        "og.Transform": { position: [2.8, 1.5, -2.2] },
        "og.PointLight": { color: [0.95, 0.48, 0.22], intensity: 5.5, distance: 8, radius: 0.2 },
      },
    },
  ],
});
