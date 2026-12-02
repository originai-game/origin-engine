import { og, defineEvent, str, type World } from "@origingame/engine";
import { must, type FloatingNumber } from "./kit-support.ts";

export const IdleUiEvent = defineEvent("IdleUiEvent", { action: str(32), value: str(64) });

export function sendIdleUi(world: World, action: string, value = "") {
  must(og.input.intent(world, IdleUiEvent, { action, value }));
}

export type BuyAmountMode = "1" | "10" | "max";
export type WorkshopTab = "generators" | "upgrades" | "prestige" | "live";

export interface IdleGeneratorItem {
  readonly id: string;
  readonly nameKey: string;
  readonly descKey: string;
  readonly icon: string;
  readonly key: string;
  readonly owned: number;
  readonly tier: number;
  readonly baseRate: number;
  readonly liveRate: number;
  readonly cycle: number;
  readonly cycleRemainingSec: number;
  readonly boost: string;
  readonly buyCount: number;
  readonly cost: number;
  readonly affordable: boolean;
}

export interface IdleUpgradeItem {
  readonly id: string;
  readonly nameKey: string;
  readonly descKey: string;
  readonly icon: string;
  readonly key: string;
  readonly level: number;
  readonly maxLevel: number;
  readonly buyCount: number;
  readonly cost: number;
  readonly affordable: boolean;
  readonly maxed: boolean;
  readonly locked: boolean;
}

export interface IdlePresentation {
  readonly coins: number;
  readonly runCoins: number;
  readonly totalCoins: number;
  readonly goal: number;
  readonly productionRate: number;
  readonly clickPower: number;
  readonly totalGenerators: number;
  readonly clicks: number;
  readonly activeTab: WorkshopTab;
  readonly selectedGen: string;
  readonly buyAmount: BuyAmountMode;
  readonly drawerOpen: boolean;
  readonly generators: readonly IdleGeneratorItem[];
  readonly upgrades: readonly IdleUpgradeItem[];
  readonly overdriveActive: boolean;
  readonly overdriveLeftSec: number;
  readonly overdriveReady: boolean;
  readonly overdriveCoolSec: number;
  readonly milestoneReached: boolean;
  readonly endless: boolean;
  readonly stardust: number;
  readonly prestigeCount: number;
  readonly prestigeGoal: number;
  readonly prestigeGain: number;
  readonly prestigeReady: boolean;
  readonly prestigeConfirming: boolean;
  readonly prestigeMulNow: number;
  readonly prestigeMulAfter: number;
  readonly offlineOpen: boolean;
  readonly offlineSeconds: number;
  readonly offlineCoins: number;
  readonly hits: readonly FloatingNumber[];
}

export const idleHud = (world: World) =>
  og.ui.scope(world, "kit").writable<IdlePresentation>("idle", {
    coins: 0,
    runCoins: 0,
    totalCoins: 0,
    goal: 200,
    productionRate: 0,
    clickPower: 2,
    totalGenerators: 0,
    clicks: 0,
    activeTab: "generators",
    selectedGen: "windmill",
    buyAmount: "1",
    drawerOpen: false,
    generators: [],
    upgrades: [],
    overdriveActive: false,
    overdriveLeftSec: 0,
    overdriveReady: true,
    overdriveCoolSec: 0,
    milestoneReached: false,
    endless: false,
    stardust: 0,
    prestigeCount: 0,
    prestigeGoal: 200,
    prestigeGain: 0,
    prestigeReady: false,
    prestigeConfirming: false,
    prestigeMulNow: 1,
    prestigeMulAfter: 1,
    offlineOpen: false,
    offlineSeconds: 0,
    offlineCoins: 0,
    hits: [],
  });
