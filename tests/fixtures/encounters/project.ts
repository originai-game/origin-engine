import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Encounters",
  id: "encounters",
  entry: "src/main.ts",
  schemas: ["src/schema/items.ts"],
  tick: 60,
  seed: 1,
});
