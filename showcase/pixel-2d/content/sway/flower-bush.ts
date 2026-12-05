import { file } from "@origingame/engine/author";

// A plant whose leaves og.Wind moves (og.Sprite.sway): the cook cuts the
// keyed still (art/prepare.ts) into parts that lean downwind in whole texels.
export default file.import({ kind: "texture", source: "assets/sway/flower-bush.png", usage: "pixel", sway: { kind: "clumps" } });
