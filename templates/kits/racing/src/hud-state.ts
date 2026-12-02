import { og, type World } from "@origingame/engine";
import { RACER_COUNT, TOTAL_LAPS, TRACK_MAP_START } from "./track.ts";

export interface TrackMapCar {
  readonly id: string;
  readonly x: number;
  readonly y: number;
  readonly heading: number;
  readonly color: string;
  readonly player: boolean;
  readonly nameKey: string;
}

export interface RacingPresentation {
  readonly lap: number;
  readonly laps: number;
  readonly position: number;
  readonly racers: number;
  readonly gained: number;
  readonly current: string;
  readonly best: string;
  readonly last: string;
  readonly sectorIndex: number;
  readonly split: string;
  readonly splitState: string;
  readonly freshBest: boolean;
  readonly finalLap: boolean;
  readonly speedKmh: number;
  readonly gear: string;
  readonly rpm: number;
  readonly rpmMax: number;
  readonly redline: number;
  readonly lights: number;
  readonly boosting: boolean;
  readonly drifting: boolean;
  readonly driftCharge: number;
  readonly bonusPoints: string;
  readonly bonusDetailKey: string;
  readonly bonusAt: number;
  readonly boostValue: number;
  readonly boostMax: number;
  readonly boostCharges: number;
  readonly boostMaxCharges: number;
  readonly boostCooldownLeft: number;
  readonly boostCooldownMax: number;
  readonly boostKey: string;
  readonly bannerKind: string;
  readonly countdownFigure: number;
  readonly bannerKey: string;
  readonly bannerDetailKind: string;
  readonly bannerAt: number;
  readonly bannerPlace: number;
  readonly drivenPath: string;
  readonly cars: readonly TrackMapCar[];
}

export const INITIAL_RACING_HUD: RacingPresentation = {
  lap: 1,
  laps: TOTAL_LAPS,
  position: 2,
  racers: RACER_COUNT,
  gained: 0,
  current: "0:00.00",
  best: "",
  last: "",
  sectorIndex: 0,
  split: "",
  splitState: "even",
  freshBest: false,
  finalLap: false,
  speedKmh: 0,
  gear: "1",
  rpm: 1200,
  rpmMax: 9000,
  redline: 7600,
  lights: 0,
  boosting: false,
  drifting: false,
  driftCharge: 0,
  bonusPoints: "",
  bonusDetailKey: "",
  bonusAt: 0,
  boostValue: 100,
  boostMax: 100,
  boostCharges: 2,
  boostMaxCharges: 2,
  boostCooldownLeft: 0,
  boostCooldownMax: 2.5,
  boostKey: "Space",
  bannerKind: "countdown",
  countdownFigure: 3,
  bannerKey: "",
  bannerDetailKind: "",
  bannerAt: 1,
  bannerPlace: 0,
  drivenPath: "",
  cars: [
    {
      id: "player",
      x: TRACK_MAP_START.x,
      y: TRACK_MAP_START.y + 14,
      heading: 0,
      color: "#1ab8f5",
      player: true,
      nameKey: "kit.racing.driver.player",
    },
  ],
};

export const racingHud = (world: World) =>
  og.ui.scope(world, "kit").writable<RacingPresentation>("racing", INITIAL_RACING_HUD);
