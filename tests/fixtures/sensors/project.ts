import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Physics sensors",
  id: "sensors",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
});
