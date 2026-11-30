// A test fixture, not a template (tests/fixtures/README.md): caves, a
// sinkhole and an arch carved into a cooked hill.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Terrain caves",
  "id": "terrain-caves",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1
});
