import { og, type World } from "@origingame/engine";
import { Soundscape, Soundstage, startAudio } from "./audio.ts";
import { Cinematography, cameraFacts, startCamera } from "./camera.ts";
import { Captain, captainFacts, startCaptain } from "./captain.ts";
import { Engines, Siegecraft, engineFacts, startEngines } from "./engines.ts";
import { buildFortress } from "./fortress.ts";
import { Horde, HordeMind, hordeFacts } from "./horde.ts";
import { must } from "./must.ts";
import { NightStarter, startSession } from "./session.ts";
import { screens } from "./screens.ts";
import { Cinderfall, Ultimate, startUltimate } from "./ultimate.ts";
import { gameCommands, mountUi, startUi, uiHelp } from "./ui.tsx";
import { Breaching, Rampart, startWalls, wallFacts } from "./walls.ts";
import { Siege, Waves, startWaves, waveFacts } from "./waves.ts";

export default og.game({
  states: screens.states,
  resources: [Horde, Rampart, Engines, Ultimate, Siege, Soundstage],
  systems: [
    screens.router,
    NightStarter,
    ...og.systems.abilities,
    ...og.systems.combat,
    Cinderfall,
    Captain,
    HordeMind,
    Siegecraft,
    Breaching,
    Waves,
    Cinematography,
    Soundscape,
    ...og.systems.rig,
  ],
  commands: gameCommands,
  commandHelp: uiHelp,
  start(world: World) {
    must(og.render.applyQuality(world, "high"));
    buildFortress(world);
    startWalls(world);
    startCaptain(world);
    startUltimate(world);
    startEngines(world);
    startWaves(world);
    startCamera(world);
    startAudio(world);
    startUi(world);
    startSession(world);
  },
  ui: mountUi,
  facts: (world: World) => ({
    tick: world.tick,
    ...captainFacts(world),
    ...hordeFacts(world),
    ...wallFacts(world),
    ...engineFacts(world),
    ...waveFacts(world),
    ...cameraFacts(world),
  }),
});
