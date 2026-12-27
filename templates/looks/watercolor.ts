import { file, ref } from "@origingame/engine/author";

export default file.look({
  // Soft painterly watercolour wash: anisotropic Kuwahara brush strokes, pooled
  // pigment rims, cold-press paper granulation in object space, wet bleed and
  // lifted warm paper dilution.
  name: "Watercolor",
  mood: "soft",
  RenderSettings: {
    screenSpaceGi: false,
    toneMapping: "agx",
    agxContrast: 1.35,
    agxSaturation: 1.4,
    autoExposure: true,
    bloom: true,
    bloomThreshold: 1.25,
    bloomIntensity: 0.15,
  },
  Stylise: {
    paintRadius: 3.5,
    paintAnisotropy: 0.65,
    paintEdgeDarkening: 0.35,
    paintBleed: 0.25,
    paintStrokes: 0.3,
    paintCanvas: ref("@canvas/watercolor.png"),
    paintCanvasStrength: 0.42,
    paintCanvasSpace: "object",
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
    saturation: -0.06,
    vibrance: 0.14,
    vignette: true,
    vignetteIntensity: 0.18,
  },
  ArtPalette: {
    maxColors: 48,
    rampSteps: 5,
  },
  ArtTexels: {
    density: 128,
    maxSize: 2048,
    filter: "linear",
  },
  ArtShape: {
    propFaces: 25000,
    characterFaces: 30000,
    normals: "smooth",
  },
});
