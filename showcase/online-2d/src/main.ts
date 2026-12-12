// Duskacre: a co-operative farm for two, played from above. The features,
// composed: each file under src/ owns one responsibility and exports what
// it adds to the game.
//
//   og run showcase/online-2d --size 960x540 --commands "0:show:playing;0.3:key_down:KeyS;2.5:quit"
import { og, type World } from "@origingame/engine";
import { Daylight, Daylit, daylightCommands, daylightFacts, startDaylight } from "./daylight.ts";
import { Field, Grow, Work, cropFacts, startCrops } from "./crops.ts";
import { ReadSoil, farmFacts, laySoil, startFarm } from "./farm.ts";
import { Hear, Look, View, Walk, farmerCommands, farmerFacts, startFarmers } from "./farmers.ts";
import { Sound, Soundtrack, audioFacts, freeAudio, startAudio } from "./audio.ts";
import { Gifts, PackBags, goodsFacts, startGoods } from "./goods.ts";
import { Deliver, Ledger, LedgerAnswers, Rewards, ledgerCommands, ledgerFacts } from "./ledger.ts";
import { SubmitInput, startInput } from "./input.ts";
import { JoinSeats, Seats, seatCommands, seatFacts, startSeats } from "./seats.ts";
import { Crows, freeCrows, startCrows } from "./crows.ts";
import { Keep, KeepFarm, saveCommands, saveFacts, startSave } from "./save.ts";
import { Shop, Trade, freeMerchant, shopFacts, startMerchant } from "./merchant.ts";
import { Platform, PlatformAnswers, Purchases, platformCommands, platformFacts, startPlatform } from "./platform.ts";
import { localeCommands, startLocale } from "./locale.ts";
import { mountUi, screens, startUi, uiCommands } from "./ui.tsx";
import { must } from "./state.ts";
import { UseYard, Yard, startYard, yardFacts } from "./yard.ts";
import { DayWeather, Rainfall, startWeather, weatherCommands, weatherFacts } from "./weather.ts";

const commands = { ...farmerCommands, ...daylightCommands, ...weatherCommands, ...seatCommands, ...platformCommands, ...ledgerCommands, ...saveCommands, ...uiCommands, ...localeCommands };
const resources = [Seats, Daylight, Rainfall, Field, Yard, Platform, Ledger, Shop, Soundtrack, Keep, Look];

function start(world: World): void {
  startInput(world);
  startSeats(world);
  startGoods(world);
  startFarm(world);
  startCrops(world);
  startYard(world);
  startMerchant(world);
  startCrows(world);
  startSave(world);
  startAudio(world);
  startPlatform(world);
  startDaylight(world);
  startWeather(world);
  startFarmers(world);
  startLocale(world);
  startUi(world);
}

// The loaded map outlives its entity: its plots get their cooked soil back first;
// what start made at run time (the merchant's grid, the crows' loop, the synth sounds) is freed.
const restart = (world: World) => {
  laySoil(world);
  freeMerchant(world);
  freeCrows(world);
  freeAudio(world);
  must(og.resetWorld(world, resources));
  start(world); // Ask the platform and the save slot anew.
  og.assert.reachable("the farm starts afresh");
};

export default og.game({
  resources,
  systems: [
    screens.router,
    SubmitInput,
    JoinSeats,
    Walk,
    Hear,
    View,
    PackBags,
    ReadSoil,
    Work,
    Grow,
    UseYard,
    PlatformAnswers,
    Purchases,
    Deliver,
    LedgerAnswers,
    Rewards,
    Gifts,
    Trade,
    Sound,
    Crows,
    KeepFarm,
    Daylit,
    DayWeather,
    ...og.systems.interact,
    ...og.systems.inventory,
    ...og.systems.abilities,
    ...og.systems.rig,
  ],
  states: screens.states,
  start,
  ui: (world: World) => mountUi(world, restart),
  commands: { ...Object.fromEntries(Object.entries(commands).map(([name, c]) => [name, c.run])), menu: restart },
  commandHelp: Object.fromEntries(Object.entries(commands).map(([name, c]) => [name, { usage: c.usage, doc: c.doc }])),
  facts: (world: World) => ({
    tick: world.tick,
    ...farmFacts(world),
    ...farmerFacts(world),
    ...cropFacts(world),
    ...goodsFacts(world),
    ...yardFacts(world),
    ...platformFacts(world),
    ...ledgerFacts(world),
    ...shopFacts(world),
    ...audioFacts(world),
    ...saveFacts(world),
    ...seatFacts(world),
    ...daylightFacts(world),
    ...weatherFacts(world),
  }),
});
