import { file } from "@origingame/engine/author";

export default file.look({
  // Physically-based daylight and golden-hour outdoor PBR: Nishita atmospheric
  // sky in clear air, soft contact shadows, GTAO and crisp AgX
  // filmic tone mapping.
  name: "Realistic Outdoor",
  mood: "warm",
  RenderSettings: {
    toneMapping: "agx",
    autoExposure: true,
    adaptSpeedUp: 1,
    adaptSpeedDown: 3,
    bloom: true,
    bloomThreshold: 1.1,
    bloomIntensity: 0.22,
    volumetricFog: true,
    contactShadows: true,
    screenSpaceGi: true,
  },
  Sky: {
    ozone: 1.1,
    groundAlbedo: [0.18, 0.2, 0.14],
  },
  PostEffects: {
    ao: true,
    aoMethod: "gtao",
    aoIntensity: 1.05,
    aoRadius: 0.7,
    contrast: 0.05,
    vibrance: 0.08,
    vignette: true,
    vignetteIntensity: 0.12,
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
