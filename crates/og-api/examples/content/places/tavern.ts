import { file } from "@origingame/engine/author";

// A tavern to walk into: this line is all of it. Its rooms, stairs, furniture,
// lamps, colliders, navmesh (#nav) and the spots where people stand (#spots)
// follow from what it is for. A house with other furniture:
//   file.place({ use: "house", seed: 7, make: "classic", models: { bed: ref("base/models/my-bed") } })
//
// The whole game that walks through it: og.systems.interact is what opens its
// doors, cupboards, drawers and chests with E.
//
//   import { defineSystem, og } from "@origingame/engine";
//
//   function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
//     if (!r.ok) throw new Error(r.reason);
//     return r.value;
//   }
//   const view = "first-person-3d";
//   const Walk = defineSystem("Walk", { reads: [og.Input, og.FirstPersonCamera], writes: [og.CharacterController] }, (_q, _t, world) => {
//     const me = world.find("me")!, to = og.rig.move(world, me, view);
//     must(world.set(me, og.CharacterController, { move: { x: to.x * 2.5, y: 0, z: to.z * 2.5 } }));
//   });
//
//   export default og.game({
//     systems: [...og.systems.rig, ...og.systems.interact, Walk],
//     start(world) {
//       must(world.instantiate(must(og.load.scene(world, "base/places/tavern")), { name: "tavern" }));
//       const spots = "base/places/tavern#spots";
//       must(og.table.load(world, spots, og.Spot));
//       const start = must(og.table.get(world, must(og.table.row(world, spots, "start")), og.Spot));
//       const me = must(world.spawn({ name: "me", position: start.position }));
//       must(world.insert(me, og.Collider, { shape: "capsule", radius: 0.28, height: 1.2, offset: { x: 0, y: 0.88, z: 0 } }));
//       must(world.insert(me, og.CharacterController, {}));
//       must(world.insert(me, og.Interactor, { action: "use", range: 2.2, cone: 0.6, sight: true, rule: "centred", eye: { x: 0, y: 1.6, z: 0 } }));
//       must(og.rig.attach(world, me, { view, eyeHeight: 1.6, azimuth: start.yaw + Math.PI }));
//       must(og.rig.defineInput(world, view));
//       must(og.input.defineAction(world, { name: "use", bindings: [{ control: "KeyE" }, { control: "pad.a" }] }));
//     },
//   });
export default file.place({ use: "tavern" });
