import { og } from "@origingame/engine";
import { Chase, ChaseView } from "./camera.ts";
import { Course, course, startCourse } from "./course.ts";
import { startDress } from "./dress.ts";
import { Ending } from "./ending.ts";
import { WheelEffects, startEffects } from "./fx.ts";
import { startGround, startRutBanks, startSlushRuts } from "./ground.ts";
import { Clock, Dash, Notes, Progress } from "./hud.tsx";
import { must } from "./must.ts";
import { Rally, Timing } from "./rally.ts";
import { startSky } from "./sky.ts";
import { Driving, Ride, WheelPoses, placeOnRoad, startCar } from "./car.ts";
import { startPools } from "./waters.ts";
import { NewGame, mountUi, screens, startUi } from "./ui.tsx";

export default og.game({
  states: screens.states,
  resources: [Course, Rally, Ride, Chase],
  systems: [screens.router, NewGame, Driving, WheelPoses, Timing, Ending, ChaseView, WheelEffects],
  commands: {
    ...screens.commands,
    // Put the car down along the stage, already racing.
    along: (world, metres) => {
      const r = must(world.resource(Rally));
      Object.assign(r, { phase: 1, along: Number(metres), left: 90, split: Math.max(0, course(world).splits.findIndex((s) => s > Number(metres))) });
      placeOnRoad(world, Number(metres));
    },
    // Stand the camera about the car, for a picture of it.
    photo: (world, [around, off, over, fov]) => {
      Object.assign(must(world.resource(Chase)), { around: Number(around), photo: Number(off), over: Number(over), photoFov: Number(fov ?? 40) });
    },
  },
  commandHelp: { ...screens.commandHelp, along: { usage: "<metres>", doc: "Stand the car on the road that far along the stage, racing." }, photo: { usage: "<degrees from the nose>:<metres off, 0 to stop>:<metres over>[:<fov>]", doc: "Look at the car from there." } },
  go: { entity: "car", steer: "steer", throttle: "throttle", brake: "brake" },
  start(world) {
    must(og.render.applyQuality(world, "high"));
    startGround(world);
    startCourse(world);
    startPools(world);
    startRutBanks(world);
    startSlushRuts(world);
    startDress(world);
    startSky(world);
    startCar(world);
    startEffects(world);
    const score = must(world.spawn({ name: "score" }));
    must(world.insert(score, og.AudioSource, { sound: must(og.load.sound(world, "base/sounds/score")), bus: "music", loop: true, volume: 0.5 }));
    startUi(world);
  },
  ui: (world) => mountUi(world, { topStart: Clock, top: Notes, bottom: () => Progress({}), bottomEnd: Dash }),
  facts: (world) => {
    const r = must(world.resource(Rally)), ride = must(world.resource(Ride));
    return { phase: r.phase, along: r.along, off: r.off, split: r.split, clock: r.clock, left: r.left, penalty: r.penalty, depth: ride.depth, surface: ride.surface, mud: must(world.get(world.find("car")!, og.Weathered)).mud };
  },
});
