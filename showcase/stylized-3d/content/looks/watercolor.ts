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
    paintAnisotropy: 0.65,
    paintEdgeDarkening: 0.35,
    paintBleed: 0.25,
    paintStrokes: 0.3,
    watercolorEdgeDarkening: 0.55,
    watercolorGranulation: 0.42,
    watercolorTurbulence: 0.3,
    watercolorDryBrush: 0.22,
    watercolorWobble: 1.1,
    watercolorDilution: 0.32,
    watercolorPaper: "#f7f1e3",
  },
  PostEffects: {
    ao: false,
    temperature: 0.08,
    saturation: -0.05,
    vibrance: 0.16,
    vignette: true,
    vignetteIntensity: 0.18,
  },
});
