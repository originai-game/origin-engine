import { og, type World } from "@origingame/engine";
import type { BannerTone } from "@origingame/engine/ui/components/hud/banner-queue.tsx";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import type { FloatingNumber } from "./kit-support.ts";

export interface ArenaAbilitySlot {
  readonly id: string;
  readonly icon: string;
  readonly nameKey: string;
  readonly action: string;
  readonly hotkey: string;
  readonly cooldown: number;
  readonly cooldownMax: number;
  readonly active: boolean;
  readonly count: number;
}

export interface ArenaStatusBuff {
  readonly id: string;
  readonly icon: string;
  readonly nameKey: string;
  readonly remaining: number;
  readonly duration: number;
  readonly expiring: boolean;
}

export interface ArenaTouchAbility {
  readonly left: number;
  readonly total: number;
  readonly charges: number;
  readonly max: number;
  readonly disabled: boolean;
}

export interface ArenaBannerEntry {
  readonly id: string;
  readonly glyph: string;
  readonly kickerKey: string;
  readonly kickerWave?: number;
  readonly titleKey: string;
  readonly subtitleKey?: string;
  readonly tone: BannerTone;
  readonly ttl: number;
}

export interface ArenaPresentation {
  readonly health: number;
  readonly healthMax: number;
  readonly wave: number;
  readonly waves: number;
  readonly waveNameKey: string;
  readonly left: number;
  readonly kills: number;
  readonly totalFoes: number;
  readonly score: number;
  readonly bestScore: number;
  readonly comboCount: number;
  readonly comboMultiplier: number;
  readonly comboRemaining: number;
  readonly comboState: "idle" | "active";
  readonly abilities: readonly ArenaAbilitySlot[];
  readonly buffs: readonly ArenaStatusBuff[];
  readonly dashTouch: ArenaTouchAbility;
  readonly shockwaveTouch: ArenaTouchAbility;
  readonly enemyBars: readonly OverheadBar[];
  readonly banners: readonly ArenaBannerEntry[];
  readonly hits: readonly FloatingNumber[];
}

export const INITIAL_ARENA_HUD: ArenaPresentation = {
  health: 6,
  healthMax: 6,
  wave: 1,
  waves: 3,
  waveNameKey: "kit.arena.wave.vanguard",
  left: 2,
  kills: 0,
  totalFoes: 7,
  score: 0,
  bestScore: 0,
  comboCount: 0,
  comboMultiplier: 1,
  comboRemaining: -1,
  comboState: "idle",
  abilities: [],
  buffs: [],
  dashTouch: { left: 0, total: 2.5, charges: 2, max: 2, disabled: false },
  shockwaveTouch: { left: 0, total: 3.5, charges: 1, max: 1, disabled: false },
  enemyBars: [],
  banners: [],
  hits: [],
};

export const arenaHud = (world: World) =>
  og.ui.scope(world, "kit").writable<ArenaPresentation>("arena", INITIAL_ARENA_HUD);
