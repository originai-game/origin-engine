import { file, ref } from "@origingame/engine/author";

export default file.scene({
  name: "Action Platformer Course",
  paths: {
    "moving-platform": {
      points: [
        [3.3, -0.7, 0],
        [4.3, -0.7, 0],
        [2.9, -0.7, 0],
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
        "og.Transform": { position: [3.3, -0.7, 0] },
        "og.RigidBody": { kind: "kinematic" },
        "og.PathFollower": { speed: 1.6, loop: true, playing: true },
      },
    },
    { name: "ledge-2", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [8.6, -0.4, 0] } } },
    { name: "checkpoint", prefab: ref("base/kit/checkpoint"), components: { "og.Transform": { position: [6.95, 0.0, 0] } } },
    { name: "spikes-0", prefab: ref("base/kit/spikes"), components: { "og.Transform": { position: [8.0, 0.14, 0] } } },
    { name: "plate", prefab: ref("base/kit/plate"), components: { "og.Transform": { position: [9.2, 0.25, 0] } } },
    {
      name: "gate",
      prefab: ref("base/kit/gate"),
      components: {
        "og.Transform": { position: [10.35, 1.1, 0] },
        "og.Door": { toggle: { entity: "plate" } },
      },
    },
    // Vertical shaft: 3D/2.5D uses stepped climb platforms inside the shaft walls.
    { name: "shaft-base", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [14.0, -0.4, 0] } } },
    { name: "shaft-wall-left", prefab: ref("base/kit/wall"), components: { "og.Transform": { position: [12.85, 3.6, 0] } } },
    { name: "shaft-wall-right", prefab: ref("base/kit/wall"), components: { "og.Transform": { position: [15.65, 1.8, 0] } } },
    { name: "shaft-step-1", prefab: ref("base/kit/step"), components: { "og.Transform": { position: [14.55, 1.2, 0] } } },
    { name: "shaft-step-2", prefab: ref("base/kit/step"), components: { "og.Transform": { position: [13.9, 2.55, 0] } } },
    // Upper arena & exit deck.
    { name: "ledge-3", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [18.1, 3.4, 0] } } },
    { name: "ledge-4", prefab: ref("base/kit/ledge"), components: { "og.Transform": { position: [22.8, 3.6, 0] } } },
    { name: "sentinel", prefab: ref("base/kit/enemy"), components: { "og.Transform": { position: [-1.4, -0.6, 0] } } },
    { name: "drone", prefab: ref("base/kit/drone"), components: { "og.Transform": { position: [18.2, 5.5, 0] } } },
    { name: "spikes-1", prefab: ref("base/kit/spikes"), components: { "og.Transform": { position: [19.6, 3.94, 0] } } },
    { name: "gem-0", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [-5.1, -1.45, 0] } } },
    { name: "gem-1", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [0.25, -0.4, 0] } } },
    { name: "gem-2", prefab: ref("base/kit/coin"), components: { "og.Transform": { position: [18.1, 4.55, 0] } } },
    { name: "exit", prefab: ref("base/kit/end"), components: { "og.Transform": { position: [23.5, 4.95, 0] } } },
  ],
});
