import { file } from "@origingame/engine/author";

// The start: three beats called out over the grid, then "go" hands the cars
// their throttles (src/race.ts).
export default file.timeline({
  name: "Countdown",
  duration: 4.4,
  tracks: [
    {
      kind: "caption",
      keys: [
        { time: 0.5, value: { speaker: "", text: "3", end: 1.4 } },
        { time: 1.5, value: { speaker: "", text: "2", end: 2.4 } },
        { time: 2.5, value: { speaker: "", text: "1", end: 3.4 } },
        { time: 3.5, value: { speaker: "", text: "GO!", end: 4.4 } },
      ],
      locales: {
        "zh-CN": {
          keys: [
            { time: 0.5, value: { speaker: "", text: "3", end: 1.4 } },
            { time: 1.5, value: { speaker: "", text: "2", end: 2.4 } },
            { time: 2.5, value: { speaker: "", text: "1", end: 3.4 } },
            { time: 3.5, value: { speaker: "", text: "出发！", end: 4.4 } },
          ],
        },
      },
    },
    { kind: "marker", keys: [{ time: 0.5, value: { name: "beat" } }, { time: 1.5, value: { name: "beat" } }, { time: 2.5, value: { name: "beat" } }, { time: 3.5, value: { name: "go" } }] },
  ],
});
