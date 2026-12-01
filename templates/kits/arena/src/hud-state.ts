import { og, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";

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
  readonly comboCount: number;
  readonly comboRemaining: number;
  readonly comboState: "idle" | "active";
  readonly abilities: readonly ArenaAbilitySlot[];
  readonly buffs: readonly ArenaStatusBuff[];
  readonly dashTouch: ArenaTouchAbility;
  readonly shockwaveTouch: ArenaTouchAbility;
  readonly hits: readonly DamageHit[];
}

export const arenaHud = (world: World) =>
  og.ui.scope(world, "kit").writable<ArenaPresentation>("arena", {
    health: 6,
    healthMax: 6,
    wave: 1,
    waves: 3,
    waveNameKey: "kit.arena.wave.vanguard",
    left: 2,
    kills: 0,
    totalFoes: 6,
    score: 0,
    comboCount: 0,
    comboRemaining: -1,
    comboState: "idle",
    abilities: [],
    buffs: [],
    dashTouch: { left: 0, total: 2.5, charges: 2, max: 2, disabled: false },
    shockwaveTouch: { left: 0, total: 3.5, charges: 1, max: 1, disabled: false },
    hits: [],
  });
