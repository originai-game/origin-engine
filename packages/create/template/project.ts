import { defineProject } from "@origingame/engine/author";

export default defineProject({
  name: "Origin Game",
  id: "origin-game",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  publish: { probe: "player", out: "dist", gate: "none" },
  // What shows before the game can draw: publish.loading { image, color }, its key art and ground. The loading screen over it: AGENTS.md, Interface.
});
