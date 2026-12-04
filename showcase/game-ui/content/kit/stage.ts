import { file, ref } from "@origingame/engine/author";

// Emberfall's square at the end of the day: the healer by the well, the
// merchant at her stall, the bone guardian before the chapel, and the herbs
// the quest sends the wayfarer for. KayKit buildings are hex-tile miniatures,
// set at five times their size against the characters.
type V3 = [number, number, number];
type Q = [number, number, number, number];
const EAST: Q = [0, 0.7071068, 0, 0.7071068];
const WEST: Q = [0, -0.7071068, 0, 0.7071068];
const NORTH: Q = [0, 1, 0, 0];

// Every village model the square places: its streaming group, so the boot
// download holds the title and menu and the village arrives behind them.
const VILLAGE = new Set<string>(["torch-lit"]);

function prop(name: string, model: string, position: V3, scale: number, quaternion: Q = [0, 0, 0, 1]) {
  VILLAGE.add(model);
  return { name, model: ref(`base/models/village/${model}`), components: { "og.Transform": { position, quaternion, scale: [scale, scale, scale] as V3 } } };
}

function torch(name: string, position: V3) {
  return {
    name,
    model: ref("base/models/village/torch-lit"),
    components: { "og.Transform": { position: [position[0], position[1] + 0.6, position[2]] as V3, scale: [1.5, 1.5, 1.5] as V3 } },
    children: [
      {
        name: `${name}-flame`,
        components: {
          "og.Transform": { position: [0, 0.75, 0] as V3 },
          "og.PointLight": { color: [1.0, 0.62, 0.28] as V3, intensity: 26, distance: 9 },
        },
      },
    ],
  };
}

export default file.scene({
  name: "Emberfall Square",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.15894, -0.2914, 0, 0.94331] },
        "og.DirectionalLight": { color: [1.0, 0.86, 0.7], intensity: 1.0 },
      },
    },
    prop("chapel", "church", [0, 0, -16], 5),
    prop("watchtower", "tower-a", [-8.5, 0, -15], 5),
    prop("windmill", "windmill", [12, 2.5, -19], 5),
    prop("market", "market", [-12, 0, -2.5], 5, EAST),
    prop("tavern", "tavern", [-12, 0, 8], 5, EAST),
    prop("smithy", "blacksmith", [12, 0, -3], 5, WEST),
    prop("house-east", "home-a", [12, 0, 7.5], 5, WEST),
    prop("house-north", "home-b", [8, 0, -13], 5),
    prop("well", "well", [3.4, 0, -1.2], 2.6),
    prop("tree-0", "trees-a-medium", [-17, 0, -9], 4.2),
    prop("tree-1", "trees-b-medium", [17, 0, -11], 4.4),
    prop("tree-2", "trees-a-medium", [-17, 0, 15], 4.0, NORTH),
    prop("tree-3", "trees-b-medium", [17, 0, 16], 4.2, NORTH),
    prop("tree-4", "trees-b-medium", [-5, 0, -23], 4.6),
    prop("tree-5", "trees-a-medium", [5, 0, -25], 4.8),
    prop("tree-6", "trees-a-medium", [21, 0, 4], 4.4),
    prop("tree-7", "trees-b-medium", [-21, 0, 2], 4.4),
    prop("crate-carrots", "crate-carrots", [-8.1, 0, 1.6], 0.42, EAST),
    prop("crate-lettuce", "crate-lettuce", [-8.4, 0, 2.6], 0.42),
    prop("crate-stack", "crate", [-8.2, 0, -6.4], 0.5, EAST),
    prop("crate-smithy", "crate", [8.4, 0, 0.6], 0.45),
    torch("torch-market-n", [-8.0, 0, -5.2]),
    torch("torch-market-s", [-8.0, 0, 0.6]),
    torch("torch-smithy", [8.2, 0, -5.6]),
    torch("torch-chapel-w", [-2.6, 0, -11.5]),
    torch("torch-chapel-e", [2.6, 0, -11.5]),
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.8, 4.0] } } },
    { name: "healer", prefab: ref("base/kit/healer"), components: { "og.Transform": { position: [1.4, 0.78, -0.2], quaternion: WEST } } },
    { name: "merchant", prefab: ref("base/kit/merchant"), components: { "og.Transform": { position: [-8.6, 0.78, -2.3], quaternion: EAST } } },
    { name: "guardian", prefab: ref("base/kit/guardian"), components: { "og.Transform": { position: [0, 0, -7.4] } } },
    { name: "herb-0", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-3.2, 0.3, -4.2] } } },
    { name: "herb-1", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-6.0, 0.3, -8.4] } } },
    { name: "herb-2", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [6.4, 0.3, -7.8] } } },
    { name: "herb-3", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [-5.6, 0.3, 5.2] } } },
    { name: "herb-4", prefab: ref("base/kit/herb"), components: { "og.Transform": { position: [6.2, 0.3, 4.6] } } },
  ],
  // VILLAGE is complete here: the entities above are built first.
  streams: {
    village: {
      assets: [...VILLAGE].map((m) => ref(`base/models/village/${m}`)),
      priority: 10,
    },
  },
});
