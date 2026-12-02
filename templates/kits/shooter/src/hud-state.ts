import { og, type World } from "@origingame/engine";
import type { DamageDirectionHit } from "@origingame/engine/ui/components/hud/damage-direction.tsx";
import type { AbilitySlotData } from "@origingame/engine/ui/components/shooter/abilities.tsx";
import type { PickupItem } from "@origingame/engine/ui/components/shooter/pickups.tsx";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import type { FloatingNumber } from "./kit-support.ts";

export interface TimedDamageDir extends DamageDirectionHit {
  readonly ttl: number;
}

export interface TimedPickupItem extends PickupItem {
  readonly ttl: number;
}

export interface ShooterHudState {
  readonly health: number;
  readonly healthMax: number;
  readonly healthGhost: number;
  readonly weaponKey: string;
  readonly mode: string;
  readonly magazine: number;
  readonly capacity: number;
  readonly reserve: number;
  readonly reloading: number;
  readonly secondaryKey: string;
  readonly secondaryAmmo: number;
  readonly secondarySwapKey: string;
  readonly spread: number;
  readonly aimed: boolean;
  readonly hit: string;
  readonly hitAt: number;
  readonly wave: number;
  readonly kills: number;
  readonly breaches: number;
  readonly total: number;
  readonly clock: string;
  readonly hurtFlash: string;
  readonly damageDirs: readonly TimedDamageDir[];
  readonly reticle: {
    readonly x: number;
    readonly y: number;
    readonly visible: boolean;
    readonly centered: boolean;
  };
  readonly radar: {
    readonly centerX: number;
    readonly centerY: number;
    readonly zoom: number;
    readonly heading: number;
    readonly blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[];
  };
  readonly enemyBars: readonly OverheadBar[];
  readonly pickups: readonly TimedPickupItem[];
  readonly abilities: readonly AbilitySlotData[];
  /** The dash's next charge: seconds left and whole, and its charges. */
  readonly dash: { readonly left: number; readonly total: number; readonly charges: number; readonly max: number };
  readonly hits: readonly FloatingNumber[];
}

export function shooterHud(world: World) {
  return og.ui.scope(world, "shooter").writable<ShooterHudState>("hud", {
    health: 5,
    healthMax: 5,
    healthGhost: 5,
    weaponKey: "kit.shooter.weapon.pulse",
    mode: "auto",
    magazine: 24,
    capacity: 24,
    reserve: 96,
    reloading: -1,
    secondaryKey: "kit.shooter.weapon.rail",
    secondaryAmmo: 8,
    secondarySwapKey: "Q",
    spread: 0,
    aimed: false,
    hit: "none",
    hitAt: 0,
    wave: 1,
    kills: 0,
    breaches: 0,
    total: 9,
    clock: "0/9",
    hurtFlash: "",
    damageDirs: [],
    reticle: { x: 0, y: 0, visible: false, centered: true },
    radar: { centerX: 0.5, centerY: 0.5, zoom: 1, heading: 0, blips: [] },
    enemyBars: [],
    pickups: [],
    abilities: [],
    dash: { left: 0, total: 2, charges: 2, max: 2 },
    hits: [],
  });
}
