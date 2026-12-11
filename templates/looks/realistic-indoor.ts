import { file } from "@origingame/engine/author";

export default file.look({
  // Physically-based interior PBR: balanced indoor exposure window, warm
  // bounced GI mood, clean SSR specular response, grounded GTAO and gentle
  // highlight bloom.
  name: "Realistic Indoor",
  mood: "warm",
  RenderSettings: {
    toneMapping: "agx",
    autoExposure: true,
    autoExposureMin: -4,
    autoExposureMax: 8,
    adaptSpeedUp: 1.5,
    adaptSpeedDown: 3,
    bloom: true,
    bloomThreshold: 1.0,
    bloomIntensity: 0.2,
    bakedLighting: true,
    screenSpaceReflections: true,
    contactShadows: true,
  },
  Environment: {
    intensity: 0.45,
  },
  PostEffects: {
    ao: true,
    aoMethod: "gtao",
    aoIntensity: 1.15,
    aoRadius: 0.55,
    aoDirect: 0.18,
    ssr: true,
    ssrMaxRoughness: 0.55,
    temperature: 0.06,
    contrast: 0.06,
    vignette: true,
    vignetteIntensity: 0.18,
  },
  ArtTexels: {
    density: 1024,
    maxSize: 4096,
    filter: "linear",
    mips: "full",
  },
  ArtShape: {
    propFaces: 300000,
    characterFaces: 150000,
    normals: "any",
  },
});
