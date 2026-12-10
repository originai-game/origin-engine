import { file } from "@origingame/engine/author";

export default file.table({
  record: "Relic",
  rows: [
    { id: "ember", values: { maxStack: 1, name: { text: { key: "relic.ember", base: "Hearth Ember" } }, glow: [1, 0.45, 0.12] } },
    { id: "feather", values: { maxStack: 1, name: { text: { key: "relic.feather", base: "Storm Feather" } }, glow: [0.55, 0.7, 1] } },
    { id: "tideglass", values: { maxStack: 1, name: { text: { key: "relic.tideglass", base: "Tide Glass" } }, glow: [0.2, 0.95, 0.8] } },
    { id: "shard", values: { maxStack: 12, name: { text: { key: "relic.shard", base: "Sea-glass Shard" } }, glow: [0.5, 0.9, 0.85] } },
    { id: "sigil", values: { maxStack: 5, name: { text: { key: "relic.sigil", base: "Glass Sigil" } }, glow: [0.7, 0.95, 1] } },
    { id: "charm", values: { maxStack: 1, name: { text: { key: "relic.charm", base: "Keeper's Charm" } }, glow: [1, 0.85, 0.5] } },
    { id: "torc", values: { maxStack: 1, name: { text: { key: "relic.torc", base: "Barrow Torc" } }, glow: [1, 0.78, 0.3] } },
  ],
});
