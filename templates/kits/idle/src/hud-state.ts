import { og, defineEvent, str, type World } from "@origingame/engine";
import { must } from "./kit-support.ts";

export const IdleUiEvent = defineEvent("IdleUiEvent", { action: str(32), value: str(64) });

export function sendIdleUi(world: World, action: string, value = "") {
  must(og.input.intent(world, IdleUiEvent, { action, value }));
}

export interface IdleGeneratorItem {
  readonly id: string;
  readonly nameKey: string;
  readonly icon: string;
  readonly key: string;
  readonly owned: number;
  readonly cost: number;
  readonly rate: number;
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
  readonly cost: number;
  readonly affordable: boolean;
  readonly maxed: boolean;
}

export interface IdlePresentation {
  readonly coins: number;
  readonly totalCoins: number;
  readonly goal: number;
  readonly productionRate: number;
  readonly clickPower: number;
  readonly totalGenerators: number;
  readonly clicks: number;
  readonly activeTab: "generators" | "upgrades";
  readonly generators: readonly IdleGeneratorItem[];
  readonly upgrades: readonly IdleUpgradeItem[];
  readonly overdriveActive: boolean;
  readonly overdriveLeftSec: number;
  readonly overdriveReady: boolean;
  readonly overdriveCoolSec: number;
  readonly endless: boolean;
  readonly prestigeTier: number;
}

export const idleHud = (world: World) =>
  og.ui.scope(world, "kit").writable<IdlePresentation>("idle", {
    coins: 0,
    totalCoins: 0,
    goal: 200,
    productionRate: 0,
    clickPower: 2,
    totalGenerators: 0,
    clicks: 0,
    activeTab: "generators",
    generators: [],
    upgrades: [],
    overdriveActive: false,
    overdriveLeftSec: 0,
    overdriveReady: true,
    overdriveCoolSec: 0,
    endless: false,
    prestigeTier: 0,
  });
