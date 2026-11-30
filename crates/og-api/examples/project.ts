// The worked examples `og api gen` cooks and prints in `og api show`: one
// content file per example, each shown on the entry of the file kind it
// declares and of every og.* function it calls. Not a template.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "API examples",
  "id": "api-examples",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1
});
