import { file } from "@origingame/engine/author";

// Put body.png in sources/parts. Keep the clip and event names your game
// plays, but supply their keys here: parts alone gives the setup pose.
// Times are seconds; translations are offsets in pixels, positive y up.
const hop = {
  name: "jump",
  duration: 0.75,
  looping: false,
  bones: [{
    bone: "body",
    translate: [
      { time: 0, value: [0, 0] },
      { time: 0.125, value: [0, -1] },
      { time: 0.375, value: [0, 6] },
      { time: 0.625, value: [0, -1] },
      { time: 0.75, value: [0, 0] },
    ],
  }],
  events: [{ time: 0.625, value: "land" }],
} as const;

export default file.rig2d({
  parts: "sources/parts",
  template: "creature",
  clips: [hop],
});
