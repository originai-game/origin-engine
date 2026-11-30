import { og } from "@origingame/engine";
import type { World } from "@origingame/engine";
import type { RpgSkills, RpgVitals } from "@origingame/engine/ui/components";

export interface RpgPresentation {
  vitals: Parameters<typeof RpgVitals>[0];
  skills: Parameters<typeof RpgSkills>[0];
}
export const rpgHud = (world: World) => og.ui.scope(world, "kit").writable<RpgPresentation>("rpg", {
  vitals: { name: "Herbalist", portrait: 0, level: 1, health: 5, healthMax: 5, mana: 0, manaMax: 0, plate: "large", down: false },
  skills: { slots: [] },
});
