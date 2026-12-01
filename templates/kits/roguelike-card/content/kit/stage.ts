import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Spire Tabletop",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [1.0, 0.94, 0.84], intensity: 1.55 },
      },
    },
    {
      name: "hearth-light",
      components: {
        "og.Transform": { position: [0, 3.6, 2.4] },
        "og.PointLight": { color: [1.0, 0.78, 0.52], intensity: 18, distance: 16, radius: 0.6 },
      },
    },
    {
      name: "rim-light",
      components: {
        "og.Transform": { position: [0, 3.2, -3.6] },
        "og.PointLight": { color: [0.46, 0.68, 1.0], intensity: 12, distance: 15, radius: 0.5 },
      },
    },
    { name: "kit-hero", prefab: ref("base/kit/hero"), components: { "og.Transform": { position: [-2.35, 0.4, 0] } } },
    { name: "enemy-0", prefab: ref("base/kit/enemy-sentinel"), components: { "og.Transform": { position: [2.35, 0.4, 0] } } },
    { name: "enemy-1", prefab: ref("base/kit/enemy-alchemist"), components: { "og.Transform": { position: [0, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "enemy-2", prefab: ref("base/kit/enemy-warden"), components: { "og.Transform": { position: [0, -30, -100], scale: [0.0001, 0.0001, 0.0001] } } },
  ],
});
