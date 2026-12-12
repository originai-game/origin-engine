import { file } from "@origingame/engine/author";

// One logical row per art texel, including on fractional-scale displays.
export default file.look({
  extends: ["pixel"],
  Stylise: { pixelHeight: 240 },
  ArtPixels: { logicalHeight: 240 },
});
