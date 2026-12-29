import { file } from "@origingame/engine/author";

// A tavern to walk into: this line is all of it. Its rooms, stairs, furniture,
// lamps, colliders, navmesh (#nav) and the spots where people stand (#spots)
// follow from what it is for. A house with other furniture:
//   file.place({ use: "house", seed: 7, make: "classic", models: { bed: ref("base/models/my-bed") } })
//
// The whole game that plays in it; a house or a shop needs only another
// `place`. Its front door is shut. og.systems.interact turns every door and
// opens it on the navmesh: the player opens one with E, as a cupboard, a drawer
// or a chest; an enemy whose og.EncounterKind has `opensDoors` comes from any
// room or the yard and lets itself out or in.
//
//   import { defineHook, defineSystem, og } from "@origingame/engine";
//
//   function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
//     if (!r.ok) throw new Error(r.reason);
//     return r.value;
//   }
//   const place = "base/places/tavern", spots = `${place}#spots`, view = "first-person-3d";
//   const Walk = defineSystem("Walk", { reads: [og.Input, og.FirstPersonCamera], writes: [og.CharacterController] }, (_q, _t, world) => {
//     const me = world.find("me")!, to = og.rig.move(world, me, view);
//     must(world.set(me, og.CharacterController, { move: { x: to.x * 2.5, y: 0, z: to.z * 2.5 } }));
//   });
//   // What an enemy is made of: here its kind's og.Mesh, which walks up to the player.
//   const Dress = defineHook("Dress", og.EncounterMember, { on: "add", reads: [og.EncounterSpawns], writes: [og.EncounterMember, og.Transform, og.Parent, og.Health, og.NavAgent, og.Crowd, og.Mesh] }, (world, foe) => {
//     const { encounter, kind } = must(world.get(foe, og.EncounterMember)), { nav } = must(world.get(encounter, og.EncounterSpawns));
//     must(world.insert(foe, og.Health, { value: 30, max: 30 }));
//     must(world.insert(foe, og.NavAgent, { nav, radius: 0.3, speed: 1.6, seeking: true, standoff: 1.2 }));
//     must(world.insert(foe, og.Crowd, {}));
//     const body = must(world.spawn({ position: { x: 0, y: 0.9, z: 0 }, parent: foe }));
//     must(world.insert(body, og.Mesh, { ...must(world.get(kind, og.Mesh)) }));
//   });
//   const Chase = defineSystem("Chase", { reads: [og.EncounterMember, og.Transform], writes: [og.NavAgent] }, (_q, _t, world) => {
//     const target = must(world.get(world.find("me")!, og.Transform)).position;
//     for (const foe of must(og.play.entitiesWith(world, "og.EncounterMember"))) must(world.set(foe, og.NavAgent, { target }));
//   });
//
//   export default og.game({
//     systems: [...og.systems.rig, ...og.systems.interact, ...og.systems.encounter, Walk, Chase],
//     hooks: [Dress],
//     start(world) {
//       must(world.instantiate(must(og.load.scene(world, place)), { name: "place" }));
//       must(og.table.load(world, spots, og.Spot));
//       const start = must(og.table.get(world, must(og.table.row(world, spots, "start")), og.Spot));
//       const me = must(world.spawn({ name: "me", position: start.position }));
//       must(world.insert(me, og.Collider, { shape: "capsule", radius: 0.28, height: 1.2, offset: { x: 0, y: 0.88, z: 0 } }));
//       must(world.insert(me, og.CharacterController, {}));
//       must(world.insert(me, og.Interactor, { action: "use", range: 2.2, cone: 0.6, sight: true, rule: "centred", eye: { x: 0, y: 1.6, z: 0 } }));
//       must(og.rig.attach(world, me, { view, eyeHeight: 1.6, azimuth: start.yaw + Math.PI }));
//       must(og.rig.defineInput(world, view));
//       must(og.input.defineAction(world, { name: "use", bindings: [{ control: "KeyE" }, { control: "pad.a" }] }));
//
//       must(world.insert(me, og.Health, { value: 100, max: 100 }));
//       must(world.insert(me, og.EncounterPlayer, {}));
//       const part = () => must(world.spawn({ bare: true }));
//       const foe = part(), wave = part(), fight = part();
//       must(world.insert(foe, og.EncounterKind, { radius: 0.35, opensDoors: true }));
//       must(world.insert(foe, og.Mesh, { geometry: must(og.render.capsuleGeometry(world, { radius: 0.3, height: 1.2 })), material: must(og.render.standardMaterial(world, {})), castShadow: true }));
//       must(world.insert(wave, og.EncounterWave, { kinds: [foe], budget: 4, restTicks: 300 }));
//       must(world.insert(fight, og.EncounterSpawns, { table: spots, place: "spawn", nav: must(og.nav.load(world, `${place}#nav`)).mesh, minDistance: 4 }));
//       must(world.insert(fight, og.Encounter, { waves: [wave] }));
//     },
//   });
export default file.place({ use: "tavern" });
