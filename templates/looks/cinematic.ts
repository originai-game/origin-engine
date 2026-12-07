import { file } from "@origingame/engine/author";

export default file.look({
  // Anamorphic filmic realism: ACES high-contrast roll-off, rich cool shadow /
  // warm highlight separation, shallow depth of field, restrained lens
  // aberration, subtle vignette and fine film grain.
  name: "Cinematic",
  mood: "high-contrast",
  RenderSettings: {
    toneMapping: "aces",
    autoExposure: true,
    adaptSpeedUp: 0.8,
    adaptSpeedDown: 2.5,
    bloom: true,
    bloomThreshold: 0.85,
    bloomKnee: 0.6,
    bloomIntensity: 0.38,
  },
  PostEffects: {
    ao: true,
    aoMethod: "gtao",
    aoIntensity: 1.1,
    depthOfField: true,
    dofFocusDistance: 12,
    dofFocusRange: 4,
    dofMaxBlur: 0.008,
    contrast: 0.14,
    balanceShadows: [-0.03, 0, 0.04],
    balanceHighlights: [0.04, 0.01, -0.03],
    saturation: -0.05,
    vibrance: 0.12,
    vignette: true,
    vignetteIntensity: 0.34,
    vignetteRadius: 0.52,
    chromaticAberration: 0.6,
    filmGrain: 0.025,
    filmGrainSize: 1.4,
  },
  ArtTexels: {
    density: 512,
    maxSize: 2048,
    filter: "linear",
    mips: "full",
  },
  ArtShape: {
    propFaces: 60000,
    characterFaces: 80000,
    normals: "smooth",
  },
});
