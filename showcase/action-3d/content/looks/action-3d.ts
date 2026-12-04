import { file } from "@origingame/engine/author";

// Ashfall Keep at the end of dusk: the engine's realistic rendering (no
// stylised base), a low sun under a hazy sky, smoke-heavy air that the
// braziers light, and a grade that keeps the firelight warm and the
// shadows cold.
export default file.look({
  antialias: "taa",
  RenderSettings: {
    bloom: true,
    bloomIntensity: 0.45,
    bloomThreshold: 1.1,
    autoExposure: true,
    autoExposureMin: -2,
    autoExposureMax: 9,
    toneMapping: "agx",
    shadowFilter: "contact",
    shadowCascades: 3,
    volumetricFog: true,
    contactShadows: true,
    softParticles: true,
  },
  PostEffects: {
    ao: true,
    aoRadius: 0.8,
    aoIntensity: 1.2,
    vignette: true,
    vignetteIntensity: 0.42,
    vignetteRadius: 0.6,
    contrast: 0.12,
    saturation: -0.08,
    temperature: 0.05,
    balanceShadows: [-0.06, 0, 0.08],
    balanceHighlights: [0.06, 0.02, -0.05],
    filmGrain: 0.025,
    sharpen: 0.25,
    motionBlur: true,
    motionBlurShutter: 0.35,
  },
  Sky: {
    haze: 4,
    airDensity: 1.4,
    stars: 0.6,
  },
  Fog: {
    enabled: true,
    color: [0.62, 0.6, 0.62],
    density: 0.012,
    heightDensity: 0.08,
    height: 0.2,
    falloff: 0.9,
    anisotropy: 0.65,
    sky: 0.4,
  },
});
