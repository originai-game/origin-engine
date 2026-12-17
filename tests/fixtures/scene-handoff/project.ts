// A test fixture, not a template: a grey-box street handed off from Blender
// (a GLB through file.import, its anchors, fixed colliders, lights and route
// through file.scene) loaded with og.load.scene and world.instantiate, a far
// block streamed in by distance, and a rider jumping the ramp under trees.
import { defineProject } from "@origingame/engine/author";

export default defineProject({
  "name": "Scene handoff fixture",
  "id": "scene-handoff",
  "entry": "src/main.ts",
  "tick": 60,
  "seed": 1
});
