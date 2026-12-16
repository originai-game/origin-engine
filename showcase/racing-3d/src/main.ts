// Ridgeline Rally: free driving on cooked hills, and races round the circuit
// against a rival in any car of the tuning table. Each feature lives in its
// own module; this file only lists them.
//
//   og run showcase/racing-3d --commands "0:show:playing;0.2:key_down:KeyW;2:key_down:KeyD;3:key_up:KeyD;3.5:quit"
//   og run showcase/racing-3d --commands "0:race:rally:1;0:show:playing;1:autopilot;1:racingline"
import { og, type World } from "@origingame/engine";
import { EngineNote, RaceSound, startAudio } from "./audio.ts";
import { ShotDirector, Shots, cameraFacts, startCamera } from "./camera.ts";
import { Drive, Driver, Ground, Speedo, WheelPoses, carFacts, startCar } from "./car.ts";
import { ControlKeeper, Controls, controlsFacts, startControls } from "./controls.ts";
import { Course, DebugLine, courseCommands, courseFacts } from "./course.ts";
import { startHills } from "./hills.ts";
import { Garage, GarageKeeper, garageCommands, garageFacts, prepareGarage } from "./garage.ts";
import { Hazard, Hazards, hazardFacts } from "./hazards.ts";
import { Headlights, lightsFacts, startLights } from "./lights.ts";
import { HudFeed } from "./hud.tsx";
import { dressRoad } from "./paddock.ts";
import { Pilots, pilotCommands } from "./pilot.ts";
import { Laps, Race, RaceDirector, raceCommands, raceFacts, startRace } from "./race.ts";
import { RecordKeeper, Records, recordsFacts, startRecords } from "./records.ts";
import { Checkpoint, Checkpoints, sessionCommands, sessionFacts, startSession } from "./session.ts";
import { startTuning } from "./tuning.ts";
import { SkidMarks, Smoke, Tyres, startTyres, tyreFacts } from "./tyres.ts";
import { MenuActions, gameCommands, mountUi, screens, startUi, uiFacts } from "./ui.tsx";

/** Each feature's start, in build order: what a later one stands on comes first; the session's fresh save is last. */
const starts: ReadonlyArray<(world: World) => void> = [startTuning, startHills, startCar, startTyres, startAudio, startCamera, startControls, startLights, startRace, startRecords, dressRoad, startUi, prepareGarage, startSession];

const facts: ReadonlyArray<(world: World) => Record<string, number | string>> = [carFacts, tyreFacts, raceFacts, courseFacts, recordsFacts, sessionFacts, controlsFacts, lightsFacts, uiFacts, cameraFacts, hazardFacts, garageFacts];

export default og.game({
  tick: 60,
  seed: 1,
  states: screens.states,
  resources: [Drive, Tyres, Course, Race, Records, Checkpoint, Shots, Hazards, Garage, Controls],
  systems: [screens.router, MenuActions, ControlKeeper, GarageKeeper, RaceDirector, Laps, Checkpoints, RecordKeeper, ShotDirector, Hazard, RaceSound, Pilots, Driver, Speedo, Ground, WheelPoses, Smoke, SkidMarks, EngineNote, Headlights, DebugLine, HudFeed, ...og.systems.cameras],
  commands: { ...gameCommands, ...raceCommands, ...pilotCommands, ...sessionCommands, ...courseCommands, ...garageCommands },
  start(world) {
    for (const start of starts) start(world);
  },
  ui: mountUi,
  facts: (world) => Object.assign({ tick: world.tick }, ...facts.map((f) => f(world))),
});
