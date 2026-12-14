import { og, type HeightmapResult, type World } from "@origingame/engine";
import { CameraDirector, Shots, cameraFacts, startCameras } from "./cameras.ts";
import { ExplorerTraversal, explorerFacts, startExplorer } from "./explorer.ts";
import { FootstepFeedback, footstepFacts, startFootsteps } from "./footsteps.ts";
import { Soundscape, soundscapeFacts, startSoundscape } from "./soundscape.ts";
import { Chart, ChartToggle, chartFacts, startChart } from "./chart.ts";
import { Grotto, GrottoWatch, grottoFacts, startGrotto } from "./grotto.ts";
import { Island, generateIsland, islandFacts, startIsland } from "./island.ts";
import { Grove, GroveGlades, sceneryFacts, startScenery } from "./scenery.ts";
import { SeaWatch, Tides, seaFacts, startSea } from "./sea.ts";
import { Journal, JournalKeeper, Keeping, journalFacts, startJournal } from "./journal.ts";
import { LoadingGate, startLoading } from "./loading.ts";
import { RoadWatch, Roads, roadFacts, startRoads } from "./roads.ts";
import { RelicLedger, Satchel, relicFacts, startGathering, startRelics } from "./relics.ts";
import { Chest, ChestKeeping, chestCommands, chestFacts, startChest } from "./chest.ts";
import { Expedition, ShrineKindling, ShrineReadiness, ShrineWards, shrineFacts, startShrines } from "./shrines.ts";
import { mountUi, screens, startUi } from "./ui.tsx";
import { Meadow, WispDrift, startMeadow, startWisps, wispFacts } from "./wisps.ts";
import { Village, VillageStreaming, startVillage, villageFacts } from "./village.ts";
import { BarrowDig, Earthworks, ShrineCourt, WetEarth, earthworksCommands, earthworksFacts, startEarthworks } from "./earthworks.ts";
import { Lodge, LodgeWatch, lodgeFacts, startLodge } from "./lodge.ts";
import { startBeginning } from "./restart.ts";
import { standCommands, standHelp } from "./stands.ts";
import { VistaCamera, Vistas, startVistas, vistaFacts } from "./vistas.ts";
import { Skies, WeatherControl, startWeather, weatherCommands, weatherFacts } from "./weather.ts";

// Each feature's start, in the order the island is built: what a later one stands on comes first.
// Each is handed the island as og.procgen generates it.
const starts: ReadonlyArray<(world: World, map: HeightmapResult) => void> = [
  startLoading,
  startIsland,
  startSea,
  startGrotto,
  startVillage,
  startRoads,
  startMeadow,
  startRelics,
  startChest,
  startShrines,
  // The grove keeps clear of the wayshrines and their caches: after the tables that place them are loaded.
  startScenery,
  startWisps,
  startEarthworks,
  startExplorer,
  startFootsteps,
  startLodge,
  startGathering,
  startCameras,
  startVistas,
  startChart,
  startWeather,
  startSoundscape,
  startUi,
  startJournal,
  // Last: the island as start built it, for a new journey.
  startBeginning,
];

const facts: ReadonlyArray<(world: World) => Record<string, number | string>> = [islandFacts, seaFacts, explorerFacts, footstepFacts, shrineFacts, relicFacts, chestFacts, sceneryFacts, villageFacts, lodgeFacts, earthworksFacts, roadFacts, wispFacts, grottoFacts, weatherFacts, soundscapeFacts, cameraFacts, vistaFacts, chartFacts, journalFacts];

export default og.game({
  states: screens.states,
  resources: [Island, Tides, Expedition, Satchel, Chest, Grove, Village, Lodge, Earthworks, Roads, Meadow, Grotto, Skies, Shots, Vistas, Chart, Journal, Keeping],
  systems: [
    screens.router,
    ExplorerTraversal,
    FootstepFeedback,
    ShrineWards,
    ShrineReadiness,
    ...og.systems.interact,
    ShrineKindling,
    LodgeWatch,
    VillageStreaming,
    BarrowDig,
    ShrineCourt,
    GroveGlades,
    RoadWatch,
    SeaWatch,
    WispDrift,
    ...og.systems.inventory,
    RelicLedger,
    ChestKeeping,
    GrottoWatch,
    WeatherControl,
    Soundscape,
    WetEarth,
    CameraDirector,
    VistaCamera,
    ChartToggle,
    JournalKeeper,
    LoadingGate,
    ...og.systems.cameras,
  ],
  commands: { ...screens.commands, ...weatherCommands, ...chestCommands, ...earthworksCommands, ...standCommands },
  commandHelp: standHelp,
  start(world) {
    const map = generateIsland();
    for (const start of starts) start(world, map);
  },
  ui: mountUi,
  facts: (world) => Object.assign({ tick: world.tick }, ...facts.map((f) => f(world))),
});
