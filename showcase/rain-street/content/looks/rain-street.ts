import { file } from "@origingame/engine/author";

// A wet street at one in the morning: sodium light, neon and black water.
export default file.look({
  antialias: "taa",
  RenderSettings: { bloom: true, bloomIntensity: 0.28, bloomThreshold: 1.2, autoExposure: true, autoExposureMin: 2, autoExposureMax: 11, adaptSpeedUp: 1.4, adaptSpeedDown: 2.5, toneMapping: "agx", agxContrast: 1.25 },
  PostEffects: { ao: true, aoRadius: 0.7, ssr: true, vignette: true, vignetteIntensity: 0.28, vignetteRadius: 0.62, sharpen: 0.2 },
});
