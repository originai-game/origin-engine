import { og, type World } from "@origingame/engine";
import { Afflictions, Vigour, afflictionCommands, afflictionFacts, afflictionHelp, startAfflictions } from "./afflictions.ts";
import { BodyLanguage, animFacts, startAnim } from "./anim.ts";
import { Soundscape, Soundstage, audioFacts, startAudio } from "./audio.ts";
import { Cinematography, Shots, cameraFacts, startCamera } from "./camera.ts";
import { Checkpoint, Checkpoints, checkpointFacts, startCheckpoint } from "./checkpoint.ts";
import { CinderHurls, Cinders, cinderFacts } from "./cinders.ts";
import { buildCourtyard } from "./courtyard.ts";
import { CrateBreaking, Crates, crateFacts, startCrates } from "./destruction.ts";
import { DebugDraws, debugCommands, debugHelp, startDebug } from "./debug.ts";
import { Arena, Duel, duelFacts } from "./duel.ts";
import { Draughts, Flask, flaskFacts, startFlask } from "./flask.ts";
import { Knight, heroFacts, startHero } from "./hero.ts";
import { Intro, IntroShot, introFacts, startIntro } from "./intro.ts";
import { Kindle, Kindling, kindleFacts, startKindle } from "./kindle.ts";
import { Flagstones, Masonries, Masonry, masonryCommands, masonryFacts, masonryHelp, startMasonry } from "./masonry.ts";
import { KnifeThrows, Knives, knifeFacts, startKnives } from "./knives.ts";
import { AlarmPlate, Plate, plateFacts, startPlate } from "./plate.ts";
import { PropPhysics, Props, propFacts, startProps } from "./props.ts";
import { RevenantBrain, revenantFacts, startRevenant } from "./revenant.ts";
import { StrideMarkers, Strides, startStrides, strideFacts } from "./strides.ts";
import { squireFacts, startSquire } from "./squire.ts";
import { Sighted, Sightlines, sightFacts, startSight } from "./sight.ts";
import { screens } from "./screens.ts";
import { NewGameStarter, gameCommands, mountUi, startUi, uiHelp } from "./ui.tsx";
import { Victory, VictoryLap, startVictory, victoryFacts } from "./victory.ts";

export default og.game({
  states: screens.states,
  resources: [Arena, Afflictions, Kindling, Crates, Masonry, Plate, Draughts, Strides, Props, Cinders, Knives, Shots, Sighted, Intro, Soundstage, Victory, Checkpoint],
  systems: [
    screens.router,
    NewGameStarter,
    ...og.systems.abilities,
    ...og.systems.cast,
    ...og.systems.combat,
    IntroShot,
    Knight,
    RevenantBrain,
    Vigour,
    CinderHurls,
    Flask,
    KnifeThrows,
    Kindle,
    CrateBreaking,
    Masonries,
    Flagstones,
    PropPhysics,
    AlarmPlate,
    Duel,
    Checkpoints,
    VictoryLap,
    BodyLanguage,
    StrideMarkers,
    Sightlines,
    Cinematography,
    Soundscape,
    DebugDraws,
    ...og.systems.rig,
  ],
  commands: { ...gameCommands, ...afflictionCommands, ...masonryCommands, ...debugCommands },
  commandHelp: { ...uiHelp, ...afflictionHelp, ...masonryHelp, ...debugHelp },
  start(world: World) {
    og.scene.preload(world, "base/scenes/keep");
    buildCourtyard(world);
    startHero(world);
    startAfflictions(world);
    startKindle(world);
    startRevenant(world);
    startSquire(world);
    startCrates(world);
    startMasonry(world);
    startProps(world);
    startPlate(world);
    startFlask(world);
    startKnives(world);
    startSight(world);
    startCamera(world);
    startAnim(world);
    startStrides(world);
    startIntro(world);
    startAudio(world);
    startVictory(world);
    startDebug(world);
    startUi(world);
    startCheckpoint(world);
  },
  ui: mountUi,
  facts: (world: World) => ({
    tick: world.tick,
    ...heroFacts(world),
    ...afflictionFacts(world),
    ...kindleFacts(world),
    ...revenantFacts(world),
    ...duelFacts(world),
    ...flaskFacts(world),
    ...knifeFacts(world),
    ...cinderFacts(world),
    ...crateFacts(world),
    ...masonryFacts(world),
    ...propFacts(world),
    ...plateFacts(world),
    ...sightFacts(world),
    ...cameraFacts(world),
    ...introFacts(world),
    ...audioFacts(world),
    ...victoryFacts(world),
    ...checkpointFacts(world),
    ...animFacts(world),
    ...strideFacts(world),
    ...squireFacts(world),
  }),
});
