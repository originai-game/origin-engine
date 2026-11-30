// A test fixture, not a template (tests/fixtures/README.md): a tiled
// generated terrain seen from four views for frame review.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Tiled terrain fixture",
  "id": "terrain-tiled",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1
});
