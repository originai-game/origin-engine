import { file } from "@origingame/engine/author";
// A simulated fireball, 6 x 6 frames: light on its soot in red, fire in the gaps in green, that fire's
// glow on the soot round it in blue, thickness in alpha.
export default file.import({ kind: "texture", source: "assets/fx/blast2.png", usage: "linear", conform: { kind: "off" } });
