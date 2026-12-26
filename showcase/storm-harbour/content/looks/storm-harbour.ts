import { file } from "@origingame/engine/author";

// A gale at the end of dusk: steel-blue sea and sky, deep but readable
// shadows, warm lamps, drawn a stop under what the meter asks so that the
// night stays a night.
export default file.look({
  antialias: "taa",
  RenderSettings: {
    toneMapping: "agx",
    agxContrast: 1.2,
    autoExposure: true,
    exposure: 0.8,
    adaptSpeedUp: 0.7,
    adaptSpeedDown: 2,
    bloom: true,
    bloomThreshold: 1.2,
    bloomKnee: 0.6,
    bloomIntensity: 0.22,
    volumetricFog: true,
  },
  PostEffects: {
    ao: true,
    aoMethod: "gtao",
    ssr: true,
    vignette: true,
    vignetteIntensity: 0.28,
    vignetteRadius: 0.6,
    contrast: 0.06,
    balanceShadows: [-0.03, 0, 0.035],
    balanceHighlights: [0.03, 0.01, -0.02],
    filmGrain: 0.018,
    sharpen: 0.2,
    motionBlur: true,
    motionBlurShutter: 0.3,
  },
});
