import { file } from "@origingame/engine/author";

// The scenery: sixteen stills cut from one generated sheet (art/prepare.ts),
// keyed into one common frame (so one sprite size draws each at the same
// scale) and stood on its feet; a prop is a clip.
const PROPS = [
  "lamp-post", "signpost", "pillar", "shrine", "grass", "ferns", "glowcaps", "redcaps",
  "boulder", "rocks", "stump", "crate", "vine", "flower-bush", "log", "fence",
];

export default file.flipbook({
  sources: PROPS.map((p) => ({ source: `assets/props/${p}.png`, clip: p })),
  key: { color: [255, 0, 255], tolerance: 0.12, holes: true },
  align: "feet",
  filter: "nearest",
});
