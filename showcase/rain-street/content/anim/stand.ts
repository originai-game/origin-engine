import { file, ref } from "@origingame/engine/author";

// The street's own standing clips, made by tools/stand.py from Quaternius' idles.
export default file.import({ kind: "model", source: "assets/anim/stand.glb", animation: { rig: ref("base/anim/person-rig") } });
