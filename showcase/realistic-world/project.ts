// The engine's realistic 3D world: an island to walk across, under a sky
// that turns from day to night and through the weather (README.md).
import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Skerra",
  id: "realistic-world",
  entry: "src/main.ts",
  tick: 60,
  seed: 1,
  scene: "island",
  scenes: { island: ref("base/scenes/island"), undergrowth: ref("base/scenes/undergrowth") },
  // The frames the release review looks at: each script sets a view at
  // time zero (views in src/views.ts), lets the weather and the streaming
  // settle, then shoots.
  screens: {
    coast: "0:spot:coast;6:screenshot:coast.png;6.1:quit",
    forest: "0:spot:forest;6:screenshot:forest.png;6.1:quit",
    summit: "0:spot:summit;6:screenshot:summit.png;6.1:quit",
    storm: "0:spot:storm;6:screenshot:storm.png;6.1:quit",
    night: "0:spot:night;6:screenshot:night.png;6.1:quit",
    mist: "0:spot:mist;6:screenshot:mist.png;6.1:quit",
  },
  publish: { probe: "player", out: "dist", loading: "game" },
  create: { form: "3d", view: "first-person-3d", platform: "desktop", input: "keyboard-mouse", players: "single", lang: ["en"] },
});
