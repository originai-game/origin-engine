import { file } from "@origingame/engine/author";

export default file.table({
  record: "CollectibleRow",
  rows: [
    { id: "gem", values: { maxStack: 10, score: 100 } },
  ],
});
