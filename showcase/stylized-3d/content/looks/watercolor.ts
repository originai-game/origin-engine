import { file } from "@origingame/engine/author";

export default file.look({
  name: "Watercolor",
  mood: "soft",
  MaterialStyle: {
    toon: false,
    outlineWidth: 0,
  },
  RenderSettings: {
    sky: true,
    toneMapping: "agx",
    autoExposure: true,
    bloom: true,
    bloomThreshold: 1.25,
    bloomIntensity: 0.18,
  },
  Stylise: {
    paintRadius: 3.5,
    paintDetail: 0.85,
    paintCharacterDetail: 1,
    paintAnisotropy: 0.65,
    paintEdgeDarkening: 0.35,
    paintBleed: 0.25,
    paintStrokes: 0.3,
    watercolorEdgeDarkening: 0.55,
    watercolorGranulation: 0.1,
    watercolorTurbulence: 0.12,
    watercolorDryBrush: 0.045,
    watercolorWobble: 0.5,
    watercolorDilution: 0.32,
    watercolorPaper: "#f7f1e3",
  },
  PostEffects: {
    ao: false,
    temperature: 0.08,
    saturation: -0.05,
    vibrance: 0.16,
    vignette: true,
    vignetteIntensity: 0.16,
  },
  Fog: {
    enabled: true,
    density: 0.0038,
    color: [0.90, 0.90, 0.94],
    anisotropy: 0.35,
    sky: 0.5,
  },
});
