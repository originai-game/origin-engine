import { file, ref } from "@origingame/engine/author";

// The village's furnishings (base/buildings/village lays them in every house)
// as one streaming group, asked for by the game (src/village.ts) as the
// explorer nears the lodge and let go as it leaves: until it is resident the
// pieces are hidden and physics collides with their proxies.
export default file.scene({
  streams: {
    furnishings: {
      priority: 5,
      assets: [ref("base/models/bed"), ref("base/models/table"), ref("base/models/cupboard"), ref("base/models/shelves")],
    },
  },
});
