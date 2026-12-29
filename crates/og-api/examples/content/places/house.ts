import { file } from "@origingame/engine/author";

// A house to live in. The game of base/places/tavern plays in it with
// `place = "base/places/house"`. Whoever lives in it, one for each bed, goes in
// and out by its doors for `opensDoors` beside their og.NavAgent; add to that
// game's start():
//
//   const nav = must(og.nav.load(world, `${place}#nav`)).mesh, town = must(og.town.open(world, { spots: [spots] }));
//   for (const who of must(og.town.residents(world, town))) {
//     const e = must(world.spawn({ position: who.position, quaternion: who.quaternion }));
//     must(world.insert(e, og.NavAgent, { nav, radius: 0.3, faceMovement: true }));
//     must(world.insert(e, og.NavFilter, { opensDoors: true }));
//     must(world.insert(e, og.Resident, { town, home: who.home, work: who.work, seed: who.seed, pace: who.pace }));
//   }
export default file.place({ use: "house" });
