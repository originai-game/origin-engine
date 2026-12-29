import { file } from "@origingame/engine/author";

export default file.look({
  // A bright, hand-painted open world. The shapes carry it: generated ground,
  // cliffs, trees and flowers grow round, plain and a little larger than life
  // (ArtShape's roundness, simplicity and exaggeration), and soft two-tone
  // light with blue shade lies over them.
  name: "Storybook",
  mood: "bright",
  RenderSettings: {
    toneMapping: "agx",
    agxContrast: 1.15,
    agxSaturation: 1.35,
    autoExposure: true,
    adaptSpeedUp: 1,
    adaptSpeedDown: 3,
    bloom: true,
    bloomThreshold: 1.2,
    bloomIntensity: 0.15,
    volumetricFog: false,
    contactShadows: false,
    screenSpaceGi: false,
  },
  MaterialStyle: {
    toon: true,
    toonSoftness: 4,
    toonAmbient: 0.35,
    shadowTint: "#4a6a9c",
    shadowTintAmount: 0.25,
    rimColor: "#fff0c8",
    rimIntensity: 0.25,
    rimPower: 3.5,
  },
  Fog: {
    enabled: true,
    color: "#c4dcf0",
    density: 0.0007,
    start: 40,
    sky: 0,
  },
  PostEffects: {
    ao: false,
    motionBlur: false,
  },
  ArtTexels: {
    density: 64,
    maxSize: 512,
    filter: "linear",
    mips: "full",
  },
  ArtShape: {
    propFaces: 6000,
    characterFaces: 12000,
    roundness: 0.8,
    simplicity: 0.75,
    exaggeration: 0.5,
  },
});
