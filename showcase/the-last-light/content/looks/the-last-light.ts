import { file } from "@origingame/engine/author";
export default file.look({
  extends: ["low-poly"],
  mood: "warm",
  // The cover's grade: deeper shadows.
  // src/climate.ts drives the exposure and the colour temperature.
  RenderSettings: { bloomIntensity: 0.22 },
  PostEffects: {
    ao: true,
    aoIntensity: 1.2,
    contrast: 0.12,
  },
});
