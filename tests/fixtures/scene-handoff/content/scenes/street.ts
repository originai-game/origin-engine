import { file, ref } from "@origingame/engine/author";
import { SUN, facing } from "../../lib/handoff.ts";

// The street as the Blender handoff gives it: the GLB's art as one static
// model, the named anchors the game finds with world.find, the fixed
// colliders, the lights, the delivery route og.path.find returns, the trees,
// and the far block's cell, streamed in as the rider comes within 40 m.
const anchor = (name: string, position: [number, number, number]) => ({ name, components: { "og.Transform": { position } } });
const oak = (i: number, position: [number, number, number]) => ({ name: `tree/${i}`, model: ref("base/models/oak"), static: true, components: { "og.Transform": { position } } });

export default file.scene({
  name: "Handoff street",
  paths: {
    "route/delivery": {
      kind: "catmullRom",
      points: [
        [0, 0, 30],
        [0, 1.5, 12],
        [0, 0, -2],
        [-2, 0, -28],
        [0, 0, -60],
      ],
    },
  },
  entities: [
    {
      name: "street",
      model: ref("base/models/street"),
      static: true,
      components: {
        "og.Transform": { position: [0, 0, 0] },
        "og.RigidBody": { kind: "fixed" },
        // The art itself is the fixed collision: every part, where its node puts it.
        "og.Collider": { shape: "trimesh", mesh: ref("base/models/street") },
      },
    },
    anchor("anchor/spawn", [0, 1, 30]),
    anchor("anchor/pickup", [0, 0, -28]),
    { name: "light/sun", components: { "og.Transform": { quaternion: facing(SUN) }, "og.DirectionalLight": { intensity: 3, castShadow: true } } },
    { name: "light/porch", components: { "og.Transform": { position: [-9.5, 2.6, -6] }, "og.PointLight": { color: [1, 0.72, 0.45], intensity: 40, distance: 9, castShadow: true } } },
    oak(0, [-5, 0, 16]),
    oak(1, [-5.5, 0, 6]),
    oak(2, [-5, 0, -4]),
    oak(3, [5.5, 0, 10]),
    oak(4, [5, 0, -12]),
    {
      name: "cell/far-block",
      components: {
        "og.Transform": { position: [0, 0, -62] },
        "og.Volume": { size: [30, 12, 30] },
        "og.StreamCell": { scene: ref("base/scenes/far-block"), load: 40, unload: 55 },
      },
    },
  ],
});
