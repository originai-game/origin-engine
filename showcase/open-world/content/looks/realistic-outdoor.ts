import { file } from "@origingame/engine/author";

export default file.look({
  name: "Realistic Outdoor",
  antialias: "taa",
  RenderSettings: {
    sky: true,
    bloom: true,
    bloomIntensity: 0.3,
    bloomThreshold: 1.15,
    autoExposure: true,
    autoExposureMin: -1,
    // In the lodge and grotto the camera can see a bright slit of outdoor sky.
    autoExposureIncident: 0.25,
    // Keep the engine's full night range. A three-hour clock jump can
    // cross the entire daylight-to-moonlight gap (~19 EV) in one tick.
    adaptSpeedUp: 30,
    adaptSpeedDown: 30,
    toneMapping: "agx",
    exposure: 1.55,
    vegetationQuality: "high",
    shadowFilter: "layered",
    shadowCascades: 3,
    volumetricFog: true,
    contactShadows: true,
  },
  PostEffects: {
    ao: true,
    aoRadius: 0.9,
    aoIntensity: 1.0,
    vignette: true,
    vignetteIntensity: 0.25,
    vignetteRadius: 0.72,
    temperature: 0.06,
    contrast: 0.16,
    saturation: 0.12,
    vibrance: 0.25,
    sharpen: 0.2,
  },
  Sky: {
    haze: 0.8,
    airDensity: 1.1,
    stars: 0.7,
  },
  Fog: {
    enabled: true,
    color: [0.76, 0.83, 0.92],
    density: 0.00018,
    heightDensity: 0.0015,
    height: 2,
    falloff: 0.65,
    anisotropy: 0.55,
    sky: 0.25,
  },
});
