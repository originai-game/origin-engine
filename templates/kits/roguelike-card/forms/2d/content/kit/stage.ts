import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Spire Tabletop 2D",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    { name: "kit-hero", prefab: ref("base/kit/hero"), components: { "og.Transform": { position: [-2.6, 0.85, 0] } } },
    { name: "enemy-0", prefab: ref("base/kit/enemy-sentinel"), components: { "og.Transform": { position: [2.6, 0.85, 0] } } },
    { name: "enemy-1", prefab: ref("base/kit/enemy-alchemist"), components: { "og.Transform": { position: [0, -80, 0], scale: [0.0001, 0.0001, 0.0001] } } },
    { name: "enemy-2", prefab: ref("base/kit/enemy-warden"), components: { "og.Transform": { position: [0, -80, 0], scale: [0.0001, 0.0001, 0.0001] } } },
  ],
});
