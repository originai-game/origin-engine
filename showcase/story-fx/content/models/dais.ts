import { file } from "@origingame/engine/author";

// The Ember Dais: a floating stone island with the Codex's brazier at its
// heart and four lanterns on its balustrade. Its floor is at y = 0, the
// brazier's rim at about 0.8 m. Its textures arrive at their mip tails and
// stream their finer levels once it is drawn.
export default file.import({ kind: "model", source: "assets/models/dais.glb", streamTextures: true });
