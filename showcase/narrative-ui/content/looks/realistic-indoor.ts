import { file } from "@origingame/engine/author";

export default file.look({
  name: "Realistic Indoor",
  antialias: "taa",
  RenderSettings: {
    sky: false,
    bloom: true,
    bloomIntensity: 0.32,
    bloomThreshold: 1.05,
    autoExposure: false,
    exposure: 1.05,
    toneMapping: "agx",
    shadowFilter: "layered",
    contactShadows: true,
  },
  PostEffects: {
    ao: true,
    aoRadius: 0.7,
    aoIntensity: 1.15,
    vignette: true,
    vignetteIntensity: 0.35,
    vignetteRadius: 0.65,
    contrast: 0.08,
    temperature: 0.06,
    balanceShadows: [-0.04, -0.01, 0.05],
    balanceHighlights: [0.06, 0.03, -0.04],
    sharpen: 0.2,
  },
});
