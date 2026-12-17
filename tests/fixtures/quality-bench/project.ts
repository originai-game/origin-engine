// A test fixture, not a template: the quality bench. Fixed CC0 assets
// (assets.lock.json, fetch-assets.py) under fixed shots and three lights, so
// frames and timings compare run to run and engine to engine. bench.sh runs it.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Quality bench fixture",
  id: "quality-bench",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  create: { form: "3d", lang: ["zh-CN"] },
});
