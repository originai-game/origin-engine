import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Runner Side-2D Course",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.62, 0] } } },
    // Starter runway deck behind the starting line (x=-12..0); course chunks stream dynamically ahead.
    { name: "deck-start", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [-6, -0.35, -0.006] } } },
  ],
});
