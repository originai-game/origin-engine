import { og, type World } from "@origingame/engine";

export interface ArenaPresentation {
  health: number;
  healthMax: number;
  kills: number;
  foes: number;
  cooldown: number;
  cooldownTotal: number;
  ended: number;
}
export const arenaHud = (world: World) => og.ui.scope(world, "kit").writable<ArenaPresentation>("arena", {
  health: 5, healthMax: 5, kills: 0, foes: 6, cooldown: 0, cooldownTotal: 0.65, ended: 0,
});
