import { file } from "@origingame/engine/author";

// Mira, the Archive's last ember-keeper: a rigged figure 1.7 m tall, skin
// and skeleton both in metres, with the clips the segments play (idle,
// breathing, the charged cast and the victory). Its
// generated rig pulls a few armpit triangles, which the skin relaxation evens.
export default file.import({ kind: "model", source: "assets/models/mira.glb", conform: "character", relaxSkin: true });
