import { file } from "@origingame/engine/author";

// The engine's night (realistic-outdoor's night variant: the clock held at
// midnight, a full moon, the stars, auto exposure) with the aurora over it.
// Everything the game lights beside it takes a night's magnitudes (src/outpost.ts).
export default file.look({
  name: "Arctic Night",
  extends: ["realistic-outdoor"],
  variant: "night",
  mood: "cold",
  antialias: "taa",
  RenderSettings: { exposure: 2.15 },
  Sky: {
    airDensity: 0.85,
    // The full moon high over the camera's left shoulder: the night's light on the snow.
    moonDirection: [-0.45, 0.7, 0.55],
  },
  // Ground haze under the falling snow: thin enough to keep the aurora and the ridge line, enough
  // low down that the far tree line recedes. The river's mist is its own og.FogVolume.
  Fog: {
    enabled: true,
    density: 0.0002,
    start: 0,
    heightDensity: 0.002,
    height: 2,
    falloff: 0.35,
    sky: 0.25,
  },
  // Vivid curtains over the bunker, towards -Z, where both cameras look.
  Aurora: {
    enabled: true,
    intensity: 20,
    distance: 260000,
    activity: 1,
    curtains: 5,
    direction: 180,
    energy: 1.5,
    speed: 0.7,
    seed: 13,
    greenColor: [0.14, 1.0, 0.58],
    redColor: [0.78, 0.22, 0.72],
    nitrogenColor: [0.28, 0.52, 1.0],
  },
  PostEffects: {
    aoIntensity: 1.15,
    // The iced pad mirrors the bunker's windows and the coolant tank.
    ssr: true,
    filmGrain: 0.012,
    vignetteIntensity: 0.22,
    temperature: -0.08,
    saturation: 0.08,
  },
});
