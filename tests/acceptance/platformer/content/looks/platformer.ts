import { file } from "@origingame/engine/author";

// Fullscreen at every aspect, with exact 4x pixels at 1080p and 8x at 2160p.
export default file.look({
  name: "Pixel",
  antialias: "off",
  // Eight tones per channel through a gentle Bayer 4 dither: the frame's
  // quantise holds anything to the look, while art the cook conformed
  // (ArtPalette) keeps its own colours.
  Stylise: {
    pixelHeight: 270,
    pixelSnap: true,
    posterize: 8,
    dither: "bayer4",
    ditherStrength: 0.5,
  },
  RenderSettings: {
    screenSpaceGi: false,
    sky: false,
    bloom: false,
    autoExposure: false,
    toneMapping: "none",
  },
  PostEffects: { ao: false },
  ArtPalette: { maxColors: 64, rampSteps: 6 },
  ArtPixels: {
    unit: 16,
    logicalHeight: 270,
    spriteSizes: [16, 32, 48],
    rotation: "cleanEdge",
    snap: true,
  },
  ArtLine: { width: 1, place: "inside" },
  ArtCamera: { projection: "orthographic", pixelPerfect: true },
});
