import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Action Platformer Course",
  paths: {
    "moving-platform": {
      points: [
        [3.2, -0.8, 0],
        [4.1, -0.8, 0],
        [2.3, -0.8, 0],
      ],
      kind: "linear",
      closed: true,
    },
  },
  entities: [
    { name: "kit-backdrop", prefab: ref("base/kit/backdrop") },
    {
      name: "key-light",
      components: {
        "og.Transform": { quaternion: [-0.382683, -0.239118, -0.099046, 0.886399] },
        "og.DirectionalLight": { color: [0.96, 0.96, 1], intensity: 1.5 },
      },
    },
    { name: "kit-player", prefab: ref("base/kit/player"), components: { "og.Transform": { position: [-6.8, -1.3, 0] } } },
    { name: "ledge-0", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [-6.5, -2.5, 0] } } },
    { name: "ledge-1", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [-1.4, -1.5, 0] } } },
    {
      name: "moving-platform",
      prefab: ref("base/kit/ledge"),
      components: {
        "og.Transform": { position: [3.2, -0.8, 0] },
        "og.RigidBody": { kind: "kinematic" },
        "og.PathFollower": { speed: 1.6, loop: true, playing: true },
      },
    },
    { name: "ledge-2", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [7.8, -0.4, 0] } } },
    { name: "ledge-3", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [12.8, 0.2, 0] } } },
    { name: "sentinel", prefab: ref("base/kit/enemy"), components: { "og.Transform": { position: [-1.4, -0.6, 0] } } },
    { name: "plate", prefab: ref("base/kit/plate"), components: { "og.Transform": { position: [6.5, 0.25, 0] } } },
    {
      name: "gate",
      prefab: ref("base/kit/gate"),
      components: {
        "og.Transform": { position: [8.6, 1.1, 0] },
        "og.Door": { toggle: { entity: "plate" } },
      },
    },
    { name: "gem-0", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [-5.1, -1.45, 0] } } },
    { name: "gem-1", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0.0, -0.45, 0] } } },
    { name: "gem-2", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [7.5, 0.75, 0] } } },
    { name: "exit", prefab: ref("base/kit/end"), components: { "og.Transform": { position: [13.5, 1.55, 0] } } },
  ],
});
