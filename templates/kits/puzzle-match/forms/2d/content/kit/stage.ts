import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Gem Vault Board 2D",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "kit-cursor",
      prefab: ref("base/kit/cursor"),
      components: { "og.Transform": { position: [0, 0, 0] } },
    },
    {
      name: "kit-select",
      prefab: ref("base/kit/select"),
      components: { "og.Transform": { position: [0, -20, 0], scale: [0.0001, 0.0001, 0.0001] } },
    },
  ],
});
