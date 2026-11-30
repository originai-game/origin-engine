// A test fixture, not a template (tests/fixtures/README.md): data tables
// (og.table) that name each other's rows, read as the game's components.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Data Tables",
  "id": "data-tables",
  "entry": "src/main.ts",
  "schemas": ["src/schema/items.ts"],
  "tick": 60,
  "seed": 1
});
