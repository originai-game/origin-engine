import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";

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

export interface TdPresentation {
  readonly gold: number;
  readonly keepHp: number;
  readonly keepMax: number;
  readonly wave: number;
  readonly waves: number;
  readonly waveNameKey: string;
  readonly waveEnemyKey: string;
  readonly waveEnemyCount: number;
  readonly waveBoss: boolean;
  readonly phase: "countdown" | "active" | "done";
  readonly countdownSec: number;
  readonly countdownTotal: number;
  readonly canCallEarly: boolean;
  readonly earlyBonus: number;
  readonly kills: number;
  readonly selectedPad: number;
  readonly selectedTowerNameKey: string;
  readonly selectedTowerTier: number;
  readonly commands: readonly TdCommandSlot[];
  readonly hits: readonly DamageHit[];
  readonly ended: number;
}

const INITIAL: TdPresentation = {
  gold: 130,
  keepHp: 8,
  keepMax: 8,
  wave: 1,
  waves: 3,
  waveNameKey: "kit.td.wave.1",
  waveEnemyKey: "kit.td.enemy.raider",
  waveEnemyCount: 4,
  waveBoss: false,
  phase: "countdown",
  countdownSec: 8,
  countdownTotal: 8,
  canCallEarly: true,
  earlyBonus: 20,
  kills: 0,
  selectedPad: 0,
  selectedTowerNameKey: "",
  selectedTowerTier: 0,
  commands: [],
  hits: [],
  ended: 0,
};

export const tdHud = (world: World) => og.ui.scope(world, "kit").writable<TdPresentation>("td", INITIAL);
