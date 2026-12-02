import { og, type World } from "@origingame/engine";
import type { BadgeTone } from "@origingame/engine/ui/controls/badge.tsx";
import type { RadarBlip } from "@origingame/engine/ui/components/shooter/radar.tsx";
import type { CompassPoi } from "@origingame/engine/ui/components/world/compass.tsx";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import type { FloatingNumber } from "./kit-support.ts";

export interface OpenWorldObjectiveStep {
  readonly id: string;
  readonly textKey: string;
  readonly done: boolean;
  readonly tag: string;
}

export interface OpenWorldAbilitySlot {
  readonly id: string;
  readonly nameKey: string;
  readonly glyph: string;
  readonly key: string;
  readonly cooldown: number;
  readonly time: string;
  readonly count: number;
  readonly ready: boolean;
  readonly disabled: boolean;
}

export interface OpenWorldTouchCooldown {
  readonly left: number;
  readonly total: number;
  readonly charges: number;
  readonly max: number;
  readonly disabled: boolean;
}

export interface OpenWorldBuffBadge {
  readonly id: string;
  readonly labelKey: string;
  readonly tone: BadgeTone;
}

export interface OpenWorldWaypoint {
  readonly id: string;
  readonly entity: number;
  readonly nameKey: string;
  readonly distance: string;
  readonly range: "near" | "mid" | "far";
}

export interface OpenWorldLootItem {
  readonly id: string;
  readonly nameKey: string;
  readonly buffKey: string;
  readonly glyph: string;
  readonly rarity: string;
  readonly ttl: number;
}

export interface OpenWorldHudState {
  readonly vitals: {
    readonly health: number;
    readonly healthMax: number;
    readonly stamina: number;
    readonly staminaMax: number;
    readonly buffs: readonly OpenWorldBuffBadge[];
  };
  readonly heading: number;
  readonly pois: readonly CompassPoi[];
  readonly radar: {
    readonly centerX: number;
    readonly centerY: number;
    readonly zoom: number;
    readonly heading: number;
    readonly blips: readonly RadarBlip[];
  };
  readonly steps: readonly OpenWorldObjectiveStep[];
  readonly abilities: readonly OpenWorldAbilitySlot[];
  readonly dashTouch: OpenWorldTouchCooldown;
  readonly pulseTouch: OpenWorldTouchCooldown;
  readonly banner: {
    readonly visible: boolean;
    readonly titleKey: string;
    readonly subtitleKey: string;
  };
  readonly prompt: {
    readonly visible: boolean;
    readonly entity: number;
    readonly verbKey: string;
    readonly nameKey: string;
  };
  readonly waypoints: readonly OpenWorldWaypoint[];
  readonly guardianBars: readonly OverheadBar[];
  readonly lootFeed: readonly OpenWorldLootItem[];
  readonly hitFlash: string;
  readonly hits: readonly FloatingNumber[];
}

export function openWorldHud(world: World) {
  return og.ui.scope(world, "openworld").writable<OpenWorldHudState>("hud", {
    vitals: { health: 6, healthMax: 6, stamina: 100, staminaMax: 100, buffs: [] },
    heading: 0,
    pois: [],
    radar: { centerX: 0.5, centerY: 0.72, zoom: 0.7, heading: 0, blips: [] },
    steps: [
      { id: "zones", textKey: "kit.openworld.step.zones", done: false, tag: "0 / 4" },
      { id: "beacons", textKey: "kit.openworld.step.beacons", done: false, tag: "0 / 3" },
      { id: "relics", textKey: "kit.openworld.step.relics", done: false, tag: "0 / 3" },
    ],
    abilities: [],
    dashTouch: { left: 0, total: 2, charges: 2, max: 2, disabled: false },
    pulseTouch: { left: 0, total: 1.25, charges: 2, max: 2, disabled: false },
    banner: { visible: false, titleKey: "", subtitleKey: "" },
    prompt: { visible: false, entity: 0, verbKey: "kit.openworld.prompt.ignite", nameKey: "kit.openworld.beacon.grove" },
    waypoints: [],
    guardianBars: [],
    lootFeed: [],
    hitFlash: "",
    hits: [],
  });
}
