import { file } from "@origingame/engine/author";

export default file.look({
  // Glowing vector lines on a dark scene: every lit material drawn as its
  // feature edges (creases past 30 degrees and its borders) in its colour and
  // emissive light, blooming, with a bright outline round the silhouettes.
  name: "Neon",
  mood: "dark",
  MaterialStyle: {
    outlineWidth: 2,
    outlineColor: "#40f0ff",
    wireframe: true,
    wireframeAngle: 30,
  },
  RenderSettings: {
    screenSpaceGi: false,
    // A black field must not be lifted towards middle grey by exposure.
    autoExposure: false,
    bloom: true,
    bloomThreshold: 0.6,
    bloomIntensity: 1.2,
    toneMapping: "agx",
    agxContrast: 1.35,
    agxSaturation: 1.4,
  },
  Environment: {
    intensity: 0.09,
  },
  // A black field: a sky with no air to scatter the sun, no stars and black
  // land under it, so only the lines and what the game makes emissive glow.
  Sky: {
    airDensity: 0,
    haze: 0,
    groundAlbedo: [0, 0, 0],
    stars: 0,
  },
  // The art contract, from the catalogue entry's palette and
  // assets: black plus 2 to 4 saturated hues; the line is the shape (geometry,
  // not an outline).
  ArtPalette: {
    maxColors: 5,
  },
});
