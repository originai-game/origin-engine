import { file } from "@origingame/engine/author";

export default file.look({
  name: "Cartoon",
  mood: "bright",
  MaterialStyle: {
    toon: true,
    shadowTint: "#3a2548",
    shadowTintAmount: 0.55,
    outlineWidth: 1.8,
    outlineDistance: 9,
    outlineNearCap: 1.15,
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
    agxContrast: 1.35,
    agxSaturation: 1.4,
    autoExposure: true,
  },
  PostEffects: {
    ao: false,
    vignette: true,
    vignetteIntensity: 0.18,
    saturation: 0.15,
  },
  Fog: {
    enabled: true,
    density: 0.0042,
    color: [0.82, 0.88, 0.96],
    anisotropy: 0.4,
    sky: 0.55,
  },
});
