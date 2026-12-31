import { file } from "@origingame/engine/author";

export default file.look({
  // Night: the clock held at midnight, so the sun is under the horizon, the
  // full moon stands opposite it and lights the land, and the stars are out.
  // The preset's auto exposure brings that light up as an eye adapted to it,
  // so the scene's own lights take a night's magnitudes beside it
  // (og.PointLight.intensity: a lamp is 0.001 to 0.03, a glowing sign's
  // emissiveIntensity 0.0001), or they are all the exposure sees.
  name: "Realistic Outdoor Night",
  DayNight: {
    enabled: true,
    start: 0,
    speed: 0,
  },
  Sky: {
    moonPhase: 0.5,
    stars: 1,
  },
  PostEffects: {
    temperature: -0.06,
    vibrance: 0,
    vignetteIntensity: 0.2,
  },
});
