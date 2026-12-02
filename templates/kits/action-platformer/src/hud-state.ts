import { og, type World } from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import type { FloatingNumber } from "./kit-support.ts";

export interface PlatformerHudState {
  readonly health: number;
  readonly healthMax: number;
  readonly gems: number;
  readonly gemGoal: number;
  readonly jumps: number;
  readonly gateOpen: boolean;
  readonly checkpointLit: boolean;
  readonly bestScore: number;
  readonly comboCount: number;
  readonly comboRemaining: number;
  readonly comboState: string;
  /** The dash ability's cooldown left and whole, in seconds. */
  readonly dashLeft: number;
  readonly dashTotal: number;
  readonly dashActive: boolean;
  /** Transient HUD notice string key ("" when hidden). */
  readonly noticeKey: string;
  /** Latest player-hit flash ID for HitFeedback ("" when none). */
  readonly hitFlash: string;
  readonly enemies: readonly OverheadBar[];
  readonly hits: readonly FloatingNumber[];
}

export function platformerHud(world: World) {
  return og.ui.scope(world, "platformer").writable<PlatformerHudState>("hud", {
    health: 5,
    healthMax: 5,
    gems: 0,
    gemGoal: 3,
    jumps: 0,
    gateOpen: false,
    checkpointLit: false,
    bestScore: 0,
    comboCount: 0,
    comboRemaining: -1,
    comboState: "idle",
    dashLeft: 0,
    dashTotal: 0.9,
    dashActive: false,
    noticeKey: "",
    hitFlash: "",
    enemies: [],
    hits: [],
  });
}
