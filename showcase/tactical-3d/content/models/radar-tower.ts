import { file } from "@origingame/engine/author";

// Kestrel 07 coastal radar, 9.2 m, in its own metres. The origin is the centre of its four
// footings on the ground, not of its bounds; the dish looks along +Z.
// Its beacon was made for daylight and takes a night's magnitude at import.
export default file.import({
  kind: "model",
  source: "assets/models/radar-tower.glb",
  streamTextures: true,
  emissiveScale: { Beacon: 0.00004 },
});
