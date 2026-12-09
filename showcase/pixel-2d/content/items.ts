import { file } from "@origingame/engine/author";

// What a runner carries (src/pickups.ts): the embers it gathers.
export default file.table({ record: "ItemRow", rows: [
  { id: "ember", values: { maxStack: 99, name: { text: { key: "items.ember", base: "Ember shard" } } } },
] });
