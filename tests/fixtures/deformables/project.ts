import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Deformable physics",
  id: "deformables",
  entry: "src/main.ts",
  tick: 60,
  seed: 7,
});
