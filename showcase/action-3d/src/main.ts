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
import { SignCasting, Signs, signFacts, startSigns } from "./signs.ts";
import { KnifeThrows, Knives, knifeFacts, startKnives } from "./knives.ts";
import { PropPhysics, Props, propFacts, startProps } from "./props.ts";
import { RevenantBrain, revenantFacts, startRevenant } from "./revenant.ts";
import { Sighted, Sightlines, sightFacts, startSight } from "./sight.ts";
import { screens } from "./screens.ts";
import { NewGameStarter, gameCommands, mountUi, startUi, uiHelp } from "./ui.tsx";
import { Cinderfall, Ultimate, startUltimate, ultimateFacts } from "./ultimate.ts";
import { Victory, VictoryLap, startVictory, victoryFacts } from "./victory.ts";

export default og.game({
  states: screens.states,
  resources: [Arena, Afflictions, Kindling, Signs, Ultimate, Crates, Draughts, Props, Cinders, Knives, Shots, Sighted, Intro, Soundstage, Victory, Checkpoint],
  systems: [
    screens.router,
    NewGameStarter,
    ...og.systems.abilities,
    ...og.systems.cast,
    ...og.systems.combat,
    IntroShot,
    Cinderfall,
    Knight,
    RevenantBrain,
    Vigour,
    CinderHurls,
    Flask,
    KnifeThrows,
    Kindle,
    SignCasting,
    CrateBreaking,
    PropPhysics,
    Duel,
    Checkpoints,
    VictoryLap,
    BodyLanguage,
    Sightlines,
    Cinematography,
    Soundscape,
    DebugDraws,
    ...og.systems.rig,
  ],
  commands: { ...gameCommands, ...afflictionCommands, ...debugCommands },
  commandHelp: { ...uiHelp, ...afflictionHelp, ...debugHelp },
  start(world: World) {
    og.scene.preload(world, "base/scenes/keep");
    buildCourtyard(world);
    startHero(world);
    startAfflictions(world);
    startKindle(world);
    startRevenant(world);
    startSigns(world);
    startUltimate(world);
    startCrates(world);
    startProps(world);
    startFlask(world);
    startKnives(world);
    startSight(world);
    startCamera(world);
    startAnim(world);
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
    ...signFacts(world),
    ...ultimateFacts(world),
    ...revenantFacts(world),
    ...duelFacts(world),
    ...flaskFacts(world),
    ...knifeFacts(world),
    ...cinderFacts(world),
    ...crateFacts(world),
    ...propFacts(world),
    ...sightFacts(world),
    ...cameraFacts(world),
    ...introFacts(world),
    ...audioFacts(world),
    ...victoryFacts(world),
    ...checkpointFacts(world),
    ...animFacts(world),
  }),
});
