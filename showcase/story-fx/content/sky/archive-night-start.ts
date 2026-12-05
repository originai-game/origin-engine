import { file } from "@origingame/engine/author";

// The same night at half the resolution: the sky the dais opens with, small
// enough to arrive before play. The full sky (archive-night) streams after
// play starts and takes its place (src/archive.ts).
export default file.environment({
  source: { equirect: "assets/sky/archive-night-start.png" },
  size: 128,
});
