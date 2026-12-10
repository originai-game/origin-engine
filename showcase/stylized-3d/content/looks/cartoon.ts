import { file } from "@origingame/engine/author";

export default file.look({
  name: "Cartoon",
  mood: "bright",
  MaterialStyle: {
    toon: true,
    shadowTint: "#3a2548",
    shadowTintAmount: 0.55,
    outlineWidth: 2.4,
    outlineDistance: 10,
    outlinePlace: "outside",
    outlineColor: "#261610",
  },
  Stylise: {
    posterize: 10,
    posterizeMode: "tone",
  },
  RenderSettings: {
    sky: true,
    bloom: true,
    bloomIntensity: 0.2,
    toneMapping: "agx",
    autoExposure: true,
  },
  PostEffects: {
    ao: false,
    vignette: true,
    vignetteIntensity: 0.2,
    saturation: 0.15,
  },
});
