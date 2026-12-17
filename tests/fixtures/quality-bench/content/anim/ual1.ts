import { file, ref } from "@origingame/engine/author";

// Quaternius Universal Animation Library 1 (CC0): 43 clips on the UE rig.
export default file.import({ kind: "model", source: "assets/character/UAL1_Standard.glb", animation: { rig: ref("base/anim/rig") } });
