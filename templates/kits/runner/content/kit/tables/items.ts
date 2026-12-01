import { file } from "@origingame/engine/author";

export default file.table({
  record: "RunnerItemRow",
  rows: [
    { id: "coin", values: { maxStack: 99, score: 100, boostRefill: 0, shieldTicks: 0 } },
    { id: "energy", values: { maxStack: 20, score: 150, boostRefill: 90, shieldTicks: 0 } },
    { id: "shield", values: { maxStack: 10, score: 200, boostRefill: 0, shieldTicks: 360 } },
  ],
});
