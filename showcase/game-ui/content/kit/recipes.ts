import { file, ref } from "@origingame/engine/author";

// The healer's cauldron: what it brews, naming rows of base/kit/items.
export default file.table({
  record: "RecipeRow",
  rows: [
    {
      id: "tonic",
      values: {
        name: { text: { key: "kit.rpg.recipe.tonic", base: "Herbal Tonic" } },
        input: { table: ref("base/kit/items"), row: "herb" },
        uses: 2,
        output: { table: ref("base/kit/items"), row: "elixir" },
        count: 1,
      },
    },
    {
      id: "poultice",
      values: {
        name: { text: { key: "kit.rpg.recipe.poultice", base: "Healing Poultice" } },
        input: { table: ref("base/kit/items"), row: "herb" },
        uses: 3,
        output: { table: ref("base/kit/items"), row: "elixir" },
        count: 2,
      },
    },
  ],
});
