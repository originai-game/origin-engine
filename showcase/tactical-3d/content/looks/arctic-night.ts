import { file } from "@origingame/engine/author";

export default file.look({
  name: "Arctic Night",
  mood: "cold",
  antialias: "taa",
  RenderSettings: {
    sky: true,
    bloom: true,
    bloomThreshold: 1.25,
    bloomIntensity: 0.25,
    toneMapping: "aces",
    autoExposure: true,
    exposure: 1,
  },
  Sky: {
    stars: 1.0,
    airDensity: 0.85,
    // A full moon high over the camera's left shoulder: the night's light on the snow.
    moonPhase: 0.5,
    moonDirection: [-0.45, 0.7, 0.55],
  },
  PostEffects: {
    ao: true,
    aoIntensity: 1.15,
    aoRadius: 0.75,
    vignette: true,
    vignetteIntensity: 0.22,
    temperature: -0.08,
    saturation: 0.08,
  },
});
