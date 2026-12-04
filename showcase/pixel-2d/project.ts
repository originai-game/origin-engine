// The engine's pixel-art showcase: a side-scrolling slice through a dusk
// forest to a ruined shrine and its stone guardian. Art is generated and
// pinned in og-assets.json (bun scripts/assets.ts ensure showcase/pixel-2d);
// art/README.md says how it was made.
//
// With no input the hero plays the level's route by itself (src/route.ts);
// the first key or button hands the hero to the player: A/D or arrows run,
// Space/W jump, J/X attack.
import { defineProject, ref } from "@origingame/engine/author";

export default defineProject({
  name: "Emberwood",
  id: "showcase-pixel-2d",
  entry: "src/main.ts",
  tick: 60,
  seed: 7,
  look: ref("base/look"),
  create: { form: "2d", view: "side-2d", look: "pixel", lang: ["en"] },
  // The frames reviewed for a release (tests/acceptance/frames.ts), each on
  // the attract route: the meadow, the hop over the bramble pit's bridge,
  // the ruins' high ledge, the guardian's first slam landing, its fall.
  screens: {
    play: "3:screenshot",
    bridge: "5.4:screenshot",
    ruins: "12.6:screenshot",
    guardian: "20.5:screenshot",
    victory: "29.6:screenshot",
  },
});
