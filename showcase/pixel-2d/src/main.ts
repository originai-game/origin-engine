// Emberwood Cavern: the features, composed. Each file under src/ owns one
// responsibility and exports what it adds to the game.
import { og, type World } from "@origingame/engine";
import { Guardian, GuardianLife, arenaFacts, startArena } from "./arena.ts";
import { Beat, Soundtrack, audioFacts, startAudio } from "./audio.ts";
import { CameraDirector, View, cameraFacts, startCamera } from "./camera.ts";
import { Checkpoint, Shrine, checkpointFacts, startCheckpoint } from "./checkpoint.ts";
import { Breakage, Rubble, destructionFacts, startDestruction } from "./destruction.ts";
import { Foes, SlimeLife, foeFacts, startFoes } from "./foes.ts";
import { Fx, PlayFx, fxFacts, startFx } from "./fx.ts";
import { Sway, VineSway, hangingFacts, startHangings } from "./hangings.ts";
import { JumpLog, SubmitInput, inputFacts, startInput } from "./input.ts";
import { Lava, LavaBurns, lavaFacts, startLava } from "./lava.ts";
import { LevelLog, LevelTiles, levelFacts, startLevel } from "./level.ts";
import { LoadingDone, startLoading } from "./loading.ts";
import { Embers, Gather, pickupFacts, startPickups } from "./pickups.ts";
import { Platforms, Rides, platformFacts, startPlatforms } from "./platforms.ts";
import { RunnerControl, runnerFacts } from "./runner.ts";
import { must } from "./state.ts";
import { JoinSeats, startSeats } from "./seats.ts";
import { mountUi, screens, startUi } from "./ui.tsx";

const resources = [Fx, JumpLog, LevelLog, Embers, Foes, Shrine, View, Guardian, Rubble, Lava, Sway, Rides, Beat];

function start(world: World): void {
  startFx(world);
  startInput(world);
  startLevel(world);
  startPickups(world);
  og.runAssets(world, startSeats);
  og.runAssets(world, startFoes);
  og.runAssets(world, startArena);
  startDestruction(world);
  startLava(world);
  og.runAssets(world, startPlatforms);
  startHangings(world);
  startCheckpoint(world);
  og.runAssets(world, startAudio);
  startCamera(world);
  startUi(world);
  startLoading(world);
}

function restart(world: World): void {
  must(og.resetWorld(world, resources));
  must(og.time.setScale(world, 1));
  start(world);
  og.assert.reachable("the cavern starts afresh");
}

export default og.game({
  states: screens.states,
  resources,
  systems: [
    ...og.systems.abilities,
    ...og.systems.interact,
    ...og.systems.inventory,
    screens.router,
    SubmitInput,
    JoinSeats,
    RunnerControl,
    LevelTiles,
    SlimeLife,
    GuardianLife,
    Breakage,
    LavaBurns,
    Platforms,
    VineSway,
    Gather,
    Checkpoint,
    PlayFx,
    Soundtrack,
    CameraDirector,
    LoadingDone,
    ...og.systems.cameras,
    ...og.systems.viewportFit,
  ],
  commands: { ...screens.commands, menu: restart },
  start,
  ui: (world: World) => mountUi(world, restart),
  facts: (world: World) => ({
    tick: world.tick,
    ...runnerFacts(world),
    ...inputFacts(world),
    ...levelFacts(world),
    ...pickupFacts(world),
    ...foeFacts(world),
    ...arenaFacts(world),
    ...destructionFacts(world),
    ...lavaFacts(world),
    ...platformFacts(world),
    ...hangingFacts(world),
    ...checkpointFacts(world),
    ...audioFacts(world),
    ...cameraFacts(world),
    ...fxFacts(world),
  }),
});
