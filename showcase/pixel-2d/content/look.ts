import { file } from "@origingame/engine/author";

// The bundled pixel look (16 texels a metre, 64-colour ramps, a one-texel
// line inside each sprite) on 240 lines: a whole 3x at 720p, so the frame
// fills a 1280 x 720 output without a border (the pixel look's 270 takes 2x
// there, 540 rows inside a border).
export default file.look({
  extends: ["pixel"],
  Stylise: { pixelHeight: 240 },
  ArtPixels: { logicalHeight: 240 },
});
