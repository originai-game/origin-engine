import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Colosseum Arena",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [1.0, 0.95, 0.88], intensity: 0.52 },
      },
    },
    { name: "pillar-0", prefab: ref("base/kit/pillar"), components: { "og.Transform": { position: [-4.8, 0, -3.6] } } },
    { name: "pillar-1", prefab: ref("base/kit/pillar"), components: { "og.Transform": { position: [4.8, 0, -3.6] } } },
    { name: "pillar-2", prefab: ref("base/kit/pillar"), components: { "og.Transform": { position: [-4.8, 0, 3.6] } } },
    { name: "pillar-3", prefab: ref("base/kit/pillar"), components: { "og.Transform": { position: [4.8, 0, 3.6] } } },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.8, 2.4] } } },
    { name: "pickup-fury", prefab: ref("base/kit/pickup-fury"), components: { "og.Transform": { position: [0, 0.45, 0.2] } } },
    { name: "pickup-heal", prefab: ref("base/kit/pickup-heal"), components: { "og.Transform": { position: [-3.0, 0.45, 0.0] } } },
    // Seven rival gladiators (Skirmishers, Ranged Archers, Armored Chargers) staged off-arena until their wave activates.
    { name: "rival-0", prefab: ref("base/kit/rival"), components: { "og.Transform": { position: [0, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "rival-1", prefab: ref("base/kit/archer"), components: { "og.Transform": { position: [-4, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "rival-2", prefab: ref("base/kit/charger"), components: { "og.Transform": { position: [4, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "rival-3", prefab: ref("base/kit/archer"), components: { "og.Transform": { position: [0, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "rival-4", prefab: ref("base/kit/charger"), components: { "og.Transform": { position: [-4, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "rival-5", prefab: ref("base/kit/archer"), components: { "og.Transform": { position: [4, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "rival-6", prefab: ref("base/kit/rival"), components: { "og.Transform": { position: [0, -30, -104], scale: [0.0001, 0.0001, 0.0001] } } },
  ],
});
