import { file } from "@origingame/engine/author";

export default file.look({
  // Dark: less light, deeper and cooler shadows, muted colour, closed edges.
  RenderSettings: {
    exposure: 0.72,
  },
  Environment: {
    intensity: 0.65,
  },
  PostEffects: {
    temperature: -0.06,
    contrast: 0.12,
    saturation: -0.2,
    balanceShadows: [-0.02, 0, 0.04],
    vignette: true,
    vignetteIntensity: 0.55,
  },
});
