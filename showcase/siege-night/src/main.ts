import { og, type World } from "@origingame/engine";
import { Soundscape, Soundstage, startAudio } from "./audio.ts";
import { Cinematography, cameraFacts, startCamera } from "./camera.ts";
import { Archery, startBolts } from "./bolts.ts";
import { Stand } from "./blows.ts";
import { Captain, captainFacts, startCaptain } from "./captain.ts";
import { Engines, Siegecraft, engineFacts, startEngines } from "./engines.ts";
import { startField } from "./field.ts";
import { buildFortress } from "./fortress.ts";
import { Garrison, GarrisonOrders, garrisonFacts, startGarrison } from "./garrison.ts";
import { Horde, HordeMind, hordeFacts } from "./horde.ts";
import { Muster, startMuster } from "./muster.ts";
import { must } from "./must.ts";
import { Pitch, Pitchwork, pitchFacts, startPitch } from "./pitch.ts";
import { plays } from "./plays.ts";
import { NightStarter, startSession } from "./session.ts";
import { screens } from "./screens.ts";
import { TheTolls, Tolls, startTolls, tollFacts } from "./tolls.ts";
import { gameCommands, mountUi, startUi, uiHelp } from "./ui.tsx";
import { Breaching, Rampart, startWalls, wallFacts } from "./walls.ts";
import { Bellbreaker, startWarlord, warlordFacts } from "./warlord.ts";
import { Siege, Waves, startWaves, waveFacts } from "./waves.ts";

/** Every effect play spawns. */
const EFFECTS = [
  "alight", "bolt-land", "ditch-fire", "fire-ring", "heave", "iron-hit", "mark-ours", "mark-theirs", "mark-warlord", "oak-hit", "pitch", "plough", "pot-break", "pyre",
  "shove", "stone-dust", "stone-fire", "stone-land", "toll", "wall-fall", "wall-hit",
];

export default og.game({
  states: screens.states,
  resources: [Stand, Horde, Rampart, Pitch, Garrison, Engines, Tolls, Siege, Soundstage, Muster],
  systems: [
    screens.router,
    NightStarter,
    ...og.systems.abilities,
    ...og.systems.combat,
    Captain,
    Pitchwork,
    GarrisonOrders,
    HordeMind,
    Siegecraft,
    TheTolls,
    Archery,
    Breaching,
    Waves,
    Bellbreaker,
    Cinematography,
    Soundscape,
    ...og.systems.rig,
  ],
  commands: gameCommands,
  commandHelp: uiHelp,
  play: plays,
  start(world: World) {
    must(og.render.applyQuality(world, "high"));
    buildFortress(world);
    startField(world);
    startWalls(world);
    startPitch(world);
    startCaptain(world);
    startBolts(world);
    startMuster(world);
    startGarrison(world);
    startEngines(world);
    startTolls(world);
    startWaves(world);
    startWarlord(world);
    startCamera(world);
    startAudio(world);
    startUi(world);
    startSession(world);
    // What the fight will draw is loaded now, so that its pipelines are built behind the title.
    for (const id of EFFECTS) must(og.load.vfx(world, `base/fx/${id}`));
    og.render.compile(world);
  },
  ui: mountUi,
  facts: (world: World) => ({
    tick: world.tick,
    ...captainFacts(world),
    ...hordeFacts(world),
    ...wallFacts(world),
    ...pitchFacts(world),
    ...garrisonFacts(world),
    ...engineFacts(world),
    ...tollFacts(world),
    ...waveFacts(world),
    ...warlordFacts(world),
    ...cameraFacts(world),
  }),
});
