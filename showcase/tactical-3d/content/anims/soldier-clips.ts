import { file } from "@origingame/engine/author";

// The squad's stance, walk and run: the clips of a rig with the commando's
// bone names, retargeted onto the commando at cook time (its own glTF holds
// only its bind pose).
export default file.import({
  kind: "model",
  source: "assets/anims/soldier-clips.glb",
});
