import { file } from "@origingame/engine/author";

// A field display stand in its own metres, origin at the centre of its feet on the ground. Its
// 2.4 x 1.8 m screen opening is centred at (0, 1.75, 0) and faces +Z; the game supplies the screen.
export default file.import({ kind: "model", source: "assets/models/field-display.glb", streamTextures: true });
