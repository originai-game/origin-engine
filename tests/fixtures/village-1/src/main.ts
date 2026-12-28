import { og, type Vector3, type World } from "@origingame/engine";
import { VIEWS } from "./views.ts";
import { START, buildLand, groundY } from "./world.ts";
import { Villager, addVillager } from "./villager.ts";
import { Walk, addWalker, placeWalker } from "./walk.ts";

export default og.game({
  systems: [Villager, Walk, ...og.systems.cameras],
  commands: {
    shot(world: World, args: readonly string[]) {
      const v = VIEWS[args[0] ?? ""];
      if (!v) throw new Error(`shot: one of ${Object.keys(VIEWS).join(", ")}`);
      placeWalker(world, { x: v.x, y: groundY(world, v.x, v.z) + v.eye, z: v.z }, v.at, v.fov ?? 50);
    },
    stand(world: World, args: readonly string[]) {
      const n = (args[0] ?? "").split(",").map(Number);
      const [x = 0, eye = 2, z = 0, ax = 0, ay = 0, az = 0, fov = 50] = n;
      placeWalker(world, { x, y: groundY(world, x, z) + eye, z }, { x: ax, y: groundY(world, ax, az) + ay, z: az } as Vector3, fov);
    },
  },
  commandHelp: {
    shot: { usage: "<name>", doc: "Stand the camera at a named place of src/views.ts." },
    stand: { usage: "<x>,<eye height>,<z>,<target x>,<target height>,<target z>[,<fov>]", doc: "Stand the camera anywhere, heights above the ground." },
  },
  go: { entity: "visitor", move: "move" },
  start(world) {
    buildLand(world);
    addVillager(world);
    addWalker(world, { x: START.x, y: groundY(world, START.x, START.z), z: START.z });
  },
});
