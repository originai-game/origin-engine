import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import type { CombatHud, ShooterRadar } from "@origingame/engine/ui/components";

export interface ShooterPresentation {
  combat: Parameters<typeof CombatHud>[0];
  radar: Parameters<typeof ShooterRadar>[0];
  reticle: { x: number; y: number; visible: boolean };
}
export const shooterHud = (world: World) => og.ui.scope(world, "kit").writable<ShooterPresentation>("combat", {
  combat: { health: 3, healthMax: 3, weapon: "Sector repeater", magazine: 24, capacity: 24, reserve: 96 },
  radar: { zoom: 1, blips: [] },
  reticle: { x: 0, y: 0, visible: false },
});
