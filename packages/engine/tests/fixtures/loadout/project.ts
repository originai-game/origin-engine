// tests/semantic-ui.test.ts's game: an inventory composed from og.ui
// behaviors, driven through the probe by keys, pad, pointer and role/name.
import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  "name": "Loadout",
  "id": "loadout",
  "entry": "src/main.ts",
  "create": {
    "form": "2d"
  },
  "tick": 60,
  "seed": 1,
  "ui": { "layout": ref("base/layout") }
});
