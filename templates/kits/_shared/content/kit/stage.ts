import { file, ref } from "@origingame/engine/author";
export default file.scene({
  name: "Kit stage",
  entities: [{ name: "kit-backdrop", prefab: ref("base/kit/backdrop") }],
});
