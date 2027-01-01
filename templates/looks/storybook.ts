import { file } from "@origingame/engine/author";

export default file.look({
  // A bright, hand-painted open world in life's own proportions. What is
  // plain is its light and its detail: two or three soft tones with blue
  // shade, crowns and swards lit as masses, large leaves and few of them,
  // cliffs in broad beds, and air that turns every ridge bluer than the last.
  name: "Storybook",
  mood: "bright",
  RenderSettings: {
    toneMapping: "agx",
    agxContrast: 1.32,
    agxSaturation: 1.35,
    exposure: 1.35,
    autoExposure: true,
    adaptSpeedUp: 1,
    adaptSpeedDown: 3,
    nightColor: "#8299c6",
    nightDepth: 1,
    bloom: true,
    // Only lamps and the sun glow, and narrowly: a wide halo whitens the
    // wall round a daylit window.
    bloomThreshold: 2,
    bloomIntensity: 0.04,
    volumetricFog: false,
    contactShadows: false,
    screenSpaceGi: false,
    // Flat ambient tones ask little of the light around them.
    giCascades: 2,
    giRays: 64,
    // Broad shapes carry an error of two pixels, and flat tones hide a lamp
    // that adds a quarter of an 8-bit step.
    lodBias: 0.5,
    lightCutoff: 0.001,
    // Broad soft clouds want no fine march.
    cloudLayers: 1,
    cloudDetail: false,
    cloudStepScale: 0.6,
    cloudTexel: 4,
  },
  MaterialStyle: {
    toon: true,
    toonSoftness: 1,
    toonBlend: 0.16,
    toonAmbient: 0.5,
    shadowTint: "#3f68b4",
    shadowTintAmount: 0.6,
    shadowDarkness: 0.25,
    rimColor: "#fff0c8",
    rimIntensity: 0.1,
    rimPower: 3.5,
  },
  // Panes of deep gold: the tone curve pales a lamp as it brightens it.
  WindowLight: {
    brightness: 7,
    color: [1, 0.4, 0.02],
  },
  Fog: {
    enabled: true,
    color: "#a8d4fa",
    density: 0.00042,
    start: 60,
    sky: 0.12,
    // Far ridges end lighter than the sky behind them.
    scattering: 1.7,
  },
  PostEffects: {
    ao: false,
    // Its surfaces are matte: nothing mirrors the screen.
    ssr: false,
    motionBlur: false,
  },
  ArtTexels: {
    density: 64,
    maxSize: 512,
    filter: "linear",
    mips: "full",
  },
  // A photograph on a wall or a road is drawn again in a few flat tones.
  ArtPalette: {
    maxColors: 8,
    rampSteps: 4,
  },
  ArtShape: {
    propFaces: 6000,
    characterFaces: 12000,
    roundness: 0.4,
    simplicity: 0.6,
    exaggeration: 0.2,
  },
});
