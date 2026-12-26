import { file } from "@origingame/engine/author";
export default file.look({
  extends: ["realistic-outdoor"],
  PostEffects: { depthOfField: false, contrast: 0.1, vibrance: 0.05, vignetteIntensity: 0.18, filmGrain: 0.012, ssr: true, motionBlur: true, motionBlurShutter: 0.18, motionBlurMaxPixels: 18 },
  RenderSettings: { bloomThreshold: 1.3, bloomIntensity: 0.14 },
});
