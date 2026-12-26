import { file } from "@origingame/engine/author";

export default file.look({
  // Anamorphic filmic realism: ACES high-contrast roll-off, rich cool shadow /
  // warm highlight separation, restrained lens aberration, subtle vignette and
  // fine film grain. Depth of field is the shot's: og.VirtualCamera.focus turns
  // it on at its subject's distance, with this look's blur.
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
    density: 2048,
    maxSize: 4096,
    filter: "linear",
    mips: "full",
  },
  ArtShape: {
    propFaces: 500000,
    characterFaces: 300000,
    normals: "any",
  },
});
