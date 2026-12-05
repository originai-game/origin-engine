import { file } from "@origingame/engine/author";

// The prologue's flight over the sea of clouds to the Archive (generated
// footage, labelled as such), streamed as it plays.
export default file.video({
  source: "assets/video/prologue.mp4",
  stream: true,
  aiGenerated: true,
  audio: false,
});
