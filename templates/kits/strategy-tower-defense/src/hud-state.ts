import { og, type World } from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import type { FloatingNumber } from "./kit-support.ts";

export interface TdCommandSlot {
  readonly id: string;
  readonly nameKey: string;
  readonly detailKey: string;
  readonly glyph: string;
  readonly key: string;
  readonly enabled: boolean;
  readonly affordable: boolean;
  readonly cost: string;
  readonly active: boolean;
  readonly reasonKey: string;
  readonly reasonCost: number;
}

export interface TdWaveEnemyRow {
  readonly id: string;
  readonly nameKey: string;
  readonly icon: string;
  readonly count: number;
  readonly boss: boolean;
}

export interface TdTowerStatRow {
  readonly id: string;
  readonly labelKey: string;
  readonly value: string;
  readonly next: string;
}

export interface TdSelectedTower {
  readonly nameKey: string;
  readonly glyph: string;
  readonly tier: number;
  readonly targeting: number;
  readonly sellRefund: number;
  readonly upgradeNameKey: string;
  readonly upgradeDescKey: string;
  readonly upgradeCost: number;
  readonly upgradeState: "affordable" | "unaffordable" | "maxed";
  readonly stats: readonly TdTowerStatRow[];
}

export interface TdPresentation {
  readonly gold: number;
  readonly keepHp: number;
  readonly keepMax: number;
  readonly wave: number;
  readonly waves: number;
  readonly waveNameKey: string;
  readonly waveEnemies: readonly TdWaveEnemyRow[];
  readonly phase: "countdown" | "active" | "done";
  readonly countdownSec: number;
  readonly countdownTotal: number;
  readonly canCallEarly: boolean;
  readonly earlyBonus: number;
  readonly kills: number;
  readonly gameSpeed: number;
  readonly matchTime: string;
  readonly selectedPad: number;
  readonly selectedTower: TdSelectedTower | null;
  readonly inspectorOpen: boolean;
  readonly focusedCommand: string;
  readonly commands: readonly TdCommandSlot[];
  readonly creepBars: readonly OverheadBar[];
  readonly hits: readonly FloatingNumber[];
  readonly bestScore: number;
  readonly ended: number;
}

const INITIAL: TdPresentation = {
  gold: 130,
  keepHp: 8,
  keepMax: 8,
  wave: 1,
  waves: 3,
  waveNameKey: "kit.td.wave.1",
  waveEnemies: [
    { id: "soldier", nameKey: "kit.td.enemy.soldier", icon: "skull", count: 3, boss: false },
    { id: "runner", nameKey: "kit.td.enemy.runner", icon: "bolt", count: 2, boss: false },
  ],
  phase: "countdown",
  countdownSec: 8,
  countdownTotal: 8,
  canCallEarly: true,
  earlyBonus: 20,
  kills: 0,
  gameSpeed: 1,
  matchTime: "0:00",
  selectedPad: 0,
  selectedTower: null,
  inspectorOpen: false,
  focusedCommand: "build-arrow",
  commands: [],
  creepBars: [],
  hits: [],
  bestScore: 0,
  ended: 0,
};

export const tdHud = (world: World) => og.ui.scope(world, "kit").writable<TdPresentation>("td", INITIAL);
