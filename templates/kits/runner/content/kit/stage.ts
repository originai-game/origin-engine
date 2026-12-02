import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Runner 3-Lane Course",
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [0.98, 0.98, 1.0], intensity: 1.55 },
      },
    },
    // Starter runway deck behind/under the starting line; course chunks stream dynamically ahead.
    { name: "track-start", prefab: ref("base/kit/track"), components: { "og.Transform": { position: [0, 0, 12] } } },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [0, 0.62, 0] } } },
  ],
});
