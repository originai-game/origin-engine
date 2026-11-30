// A test fixture, not a template (tests/fixtures/README.md): og.systems.inventory
// with a bag, a chest, pickups on a walk and an item table.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Inventory Chest",
  "id": "inventory-chest",
  "entry": "src/main.ts",
  "schemas": ["src/schema/items.ts"],
  "tick": 60,
  "seed": 7
});
