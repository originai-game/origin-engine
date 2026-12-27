import { file } from "@origingame/engine/author";
export default file.look({
  extends: ["realistic-outdoor"],
  // Clear mountain air: the hills keep their contrast, and the dust is the car's own.
  Fog: { density: 0.00002, heightDensity: 0 },
  Sky: { haze: 0.7, airDensity: 1.15 },
  PostEffects: { depthOfField: false, contrast: 0.1, vibrance: 0.05, vignetteIntensity: 0.18, filmGrain: 0.012, ssr: true, motionBlur: true, motionBlurShutter: 0.18, motionBlurMaxPixels: 18 },
  RenderSettings: { exposure: 2, bloomThreshold: 1.3, bloomIntensity: 0.14 },
});
