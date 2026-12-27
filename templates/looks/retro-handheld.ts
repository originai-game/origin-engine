import { file, ref } from "@origingame/engine/author";

export default file.look({
  // Classic portable handheld aesthetic: crisp 180-line pixel grid, strict
  // four-tone handheld palette quantisation with ordered Bayer 4x4 dithering
  // and nearest-neighbour pixel snapping.
  name: "Retro Handheld",
  mood: "soft",
  antialias: "off",
  Stylise: {
    pixelHeight: 180,
    pixelSnap: true,
    palette: ref("@palettes/handheld4.hex"),
    dither: "bayer4",
    ditherStrength: 0.75,
    ditherScale: 1,
  },
  RenderSettings: {
    screenSpaceGi: false,
    sky: false,
    bloom: false,
    autoExposure: false,
    toneMapping: "none",
  },
  PostEffects: {
    ao: false,
  },
  ArtPalette: {
    colors: ref("@palettes/handheld4.hex"),
    strict: true,
    maxColors: 4,
    rampSteps: 4,
    dither: "bayer4",
  },
  ArtPixels: {
    unit: 16,
    logicalHeight: 180,
    spriteSizes: [16, 32],
    rotation: "nearest",
    snap: true,
  },
  ArtLine: {
    width: 1,
    place: "inside",
  },
  ArtCamera: {
    projection: "orthographic",
    pixelPerfect: true,
  },
});
