import { og } from "@origingame/engine";
import { Chase, ChaseView } from "./camera.ts";
import { Course, course, startCourse } from "./course.ts";
import { Ending } from "./ending.ts";
import { WheelEffects, startEffects } from "./fx.ts";
import { startGround } from "./ground.ts";
import { Clock, Dash, Notes, Progress } from "./hud.tsx";
import { must } from "./must.ts";
import { Rally, Timing } from "./rally.ts";
import { Skies, startSky } from "./sky.ts";
import { Driving, Ride, WheelPoses, placeOnRoad, startTruck } from "./truck.ts";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  resources: [Course, Rally, Ride, Chase],
  systems: [screens.router, NewGame, Driving, WheelPoses, Timing, Ending, Skies, ChaseView, WheelEffects],
  commands: {
    ...screens.commands,
    // For tests and captures: hand the controls to the test driver.
    pilot: (world, on) => { must(world.resource(Rally)).auto = Number(on); },
    // Put the truck down along the stage, already racing.
    along: (world, metres) => {
      const r = must(world.resource(Rally));
      Object.assign(r, { phase: 1, along: Number(metres), left: 90, split: Math.max(0, course(world).splits.findIndex((s) => s > Number(metres))) });
      placeOnRoad(world, Number(metres));
    },
  },
  commandHelp: { ...screens.commandHelp, pilot: { usage: "<0|1>", doc: "Hand the controls to the test driver, or back." }, along: { usage: "<metres>", doc: "Stand the truck on the road that far along the stage, racing." } },
  start(world) {
    must(og.render.applyQuality(world, "high"));
    startGround(world);
    startCourse(world);
    startSky(world);
    startTruck(world);
    startEffects(world);
    const score = must(world.spawn({ name: "score" }));
    must(world.insert(score, og.AudioSource, { sound: must(og.load.sound(world, "base/sounds/score")), bus: "music", loop: true, volume: 0.5 }));
    startUi(world);
  },
  ui: (world) => mountUi(world, { topStart: Clock, top: Notes, bottom: () => Progress({}), bottomEnd: Dash }),
  facts: (world) => {
    const r = must(world.resource(Rally)), ride = must(world.resource(Ride));
    return { phase: r.phase, along: r.along, off: r.off, split: r.split, clock: r.clock, left: r.left, penalty: r.penalty, depth: ride.depth, surface: ride.surface };
  },
});
