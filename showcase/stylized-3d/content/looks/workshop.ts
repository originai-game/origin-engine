import { file } from "@origingame/engine/author";

export default file.look({
  name: "Quayside",
  antialias: "taa",
  MaterialStyle: { toon: false, outlineWidth: 0, rimIntensity: 0 },
  RenderSettings: {
    bakedLighting: true, sky: true, autoExposure: true, toneMapping: "agx",
    bloom: true, bloomIntensity: 0.12, bloomThreshold: 1.2,
    shadowFilter: "layered", shadowCascades: 3, contactShadows: true, volumetricFog: true,
  },
  PostEffects: { ssr: true, ao: true, aoRadius: 0.22, vignette: true, vignetteIntensity: 0.16 },
  Fog: { enabled: true, density: 0.016, color: [0.91, 0.82, 0.72], anisotropy: 0.46, sky: 0.2 },
  Sky: {},
});
