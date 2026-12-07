import { file } from "@origingame/engine/author";

export default file.look({
  // Physically-based daylight and golden-hour outdoor PBR: Nishita atmospheric
  // sky, distance/height aerial mist, soft contact shadows, GTAO and crisp AgX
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
    haze: 1.35,
    airDensity: 1.05,
    ozone: 1.1,
    groundAlbedo: [0.18, 0.2, 0.14],
  },
  Fog: {
    enabled: true,
    color: [0.92, 0.88, 0.82],
    density: 0.0018,
    start: 40,
    heightDensity: 0.004,
    height: 8,
    falloff: 0.08,
    scattering: 1.15,
    anisotropy: 0.65,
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
    density: 256,
    maxSize: 2048,
    filter: "linear",
    mips: "full",
  },
  ArtShape: {
    propFaces: 40000,
    characterFaces: 60000,
    normals: "smooth",
  },
});
