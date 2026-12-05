import { file, ref } from "@origingame/engine/author";

// The island's scene: empty, since src/main.ts builds the world once its
// streaming groups have arrived. Delivery is in three steps, so the page's
// boot carries only the engine, the game, the loading screen and the
// textures' mip tails (each texture's full chain streams in when it is big
// on screen):
// - `ground`, the terrain, and `trees`, the forests: what the first frame
//   needs, before play starts;
// - `undergrowth`, the rocks, ferns and flowers, declared by
//   content/scenes/undergrowth.ts: asked for once play has started, and
//   faded in as it arrives.
const tree = (m: string) => ref(`base/models/trees/${m}`);
export default file.scene({
  name: "Skerra",
  entities: [],
  streams: {
    ground: { assets: [ref("base/terrain/island")], priority: 10 },
    trees: { assets: ["spruce", "pine", "birch"].map(tree), priority: 8 },
  },
});
