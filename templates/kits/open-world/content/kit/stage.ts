import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Sunlit Valley",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [1.0, 0.96, 0.86], intensity: 0.52 },
      },
    },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.8, 6.0] } } },
    // Four discoverable regional trigger zones (sensor colliders).
    {
      name: "zone-outpost",
      components: {
        "og.Transform": { position: [0, 1.0, 6.0] },
        "og.Collider": { shape: "box", size: [7.2, 3.0, 4.6], sensor: true },
      },
    },
    {
      name: "zone-grove",
      components: {
        "og.Transform": { position: [-7.8, 1.0, 0.6] },
        "og.Collider": { shape: "box", size: [7.4, 3.0, 7.2], sensor: true },
      },
    },
    {
      name: "zone-ruins",
      components: {
        "og.Transform": { position: [0, 1.0, -6.6] },
        "og.Collider": { shape: "box", size: [8.6, 3.0, 6.4], sensor: true },
      },
    },
    {
      name: "zone-watchtower",
      components: {
        "og.Transform": { position: [7.8, 1.0, 0.6] },
        "og.Collider": { shape: "box", size: [7.4, 3.0, 7.2], sensor: true },
      },
    },
    // Three regional beacon shrines (Interactor + Toggle).
    { name: "beacon-grove", prefab: ref("base/kit/beacon"), components: { "og.Transform": { position: [-7.5, 0, -0.8] } } },
    { name: "beacon-ruins", prefab: ref("base/kit/beacon"), components: { "og.Transform": { position: [0, 0, -7.4] } } },
    { name: "beacon-watchtower", prefab: ref("base/kit/beacon"), components: { "og.Transform": { position: [7.5, 0, -0.8] } } },
    // Three ancient relics backed by TableRow auto-loading (base/kit/tables/relics).
    {
      name: "relic-0",
      prefab: ref("base/kit/relic"),
      components: {
        "og.Transform": { position: [0, 0.35, 2.6] },
        "og.ItemStack": { item: { table: ref("base/kit/tables/relics"), row: "amber-shard" }, count: 1 },
      },
    },
    {
      name: "relic-1",
      prefab: ref("base/kit/relic"),
      components: {
        "og.Transform": { position: [-4.2, 0.35, 0.6] },
        "og.ItemStack": { item: { table: ref("base/kit/tables/relics"), row: "moss-sigil" }, count: 1 },
      },
    },
    {
      name: "relic-2",
      prefab: ref("base/kit/relic"),
      components: {
        "og.Transform": { position: [4.2, 0.35, 0.6] },
        "og.ItemStack": { item: { table: ref("base/kit/tables/relics"), row: "starlight-core" }, count: 1 },
      },
    },
    // Two patrolling world guardians near Ancient Ruins and Watchtower Ridge.
    {
      name: "guardian-0",
      prefab: ref("base/kit/guardian"),
      components: {
        "og.Transform": { position: [-1.8, 0, -4.6] },
        "og.AiAgent": { behaviour: ref("base/kit/guardian-ruins-ai"), active: true, thinkEveryTicks: 1 },
      },
    },
    {
      name: "guardian-1",
      prefab: ref("base/kit/guardian"),
      components: {
        "og.Transform": { position: [6.2, 0, -3.0] },
        "og.AiAgent": { behaviour: ref("base/kit/guardian-ridge-ai"), active: true, thinkEveryTicks: 1 },
      },
    },
  ],
});
