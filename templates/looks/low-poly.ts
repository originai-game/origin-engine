import { file } from "@origingame/engine/author";

export default file.look({
  // Broad planar facets with toy-bright colours and tactile contacts.
  // Tiny bevels catch light; unlike the former toy preset the playfield
  // stays sharp and the low polygon budget is not smoothed away.
  name: "Low-poly",
  mood: "bright",
  MaterialStyle: {
    flatShading: true,
    surface: "plastic",
  },
  RenderSettings: {
    screenSpaceGi: false,
    toneMapping: "agx",
    agxContrast: 1.35,
    agxSaturation: 1.4,
    autoExposure: true,
    adaptSpeedUp: 1,
    adaptSpeedDown: 3,
  },
  PostEffects: {
    vignette: true,
    vignetteIntensity: 0.2,
    ao: true,
    aoIntensity: 1.2,
  },
  // The art contract, from the catalogue entry's palette and
  // assets: 16 to 32 colours, one per material; characters 300 to 1500
  // triangles, props 50 to 500, flat facets; no textures: with flat normals
  // and no ArtTexels the cook bakes each face one colour (the texture's mean
  // over it, cut to the palette), so the facets read as colour fields.
  ArtPalette: {
    maxColors: 32,
  },
  ArtShape: {
    propFaces: 500,
    characterFaces: 1500,
    normals: "flat",
    bevel: 0.015,
  },
});
