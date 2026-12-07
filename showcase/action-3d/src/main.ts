import { og, type World } from "@origingame/engine";
import { buildCourtyard, buildFighters, defineCombatInputs } from "./arena.ts";
import { OpponentAI } from "./foe.ts";
import { HeroCombat } from "./hero.ts";
import { CombatHud } from "./hud.tsx";
import { CombatImpact } from "./impact.ts";
import { Shell, shellCommands, shellStates, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { Arena, Hero, Opponent } from "./state.ts";

function arenaFacts(world: World) {
  const k = world.find("knight");
  const f = world.find("revenant-0");
  const arena = world.resource(Arena);
  const kT = k !== null ? world.get(k, og.Transform) : null;
  const kHp = k !== null ? world.get(k, og.Health) : null;
  const kHero = k !== null ? world.get(k, Hero) : null;
  const kCc = k !== null ? world.get(k, og.CharacterController) : null;
  const kHurt = k !== null ? world.get(k, og.Hurt) : null;
  const fHp = f !== null ? world.get(f, og.Health) : null;
  const fOpp = f !== null ? world.get(f, Opponent) : null;
  return {
    tick: world.tick,
    heroX: kT?.ok ? Number(kT.value.position.x.toFixed(3)) : 0,
    heroY: kT?.ok ? Number(kT.value.position.y.toFixed(3)) : 0,
    heroZ: kT?.ok ? Number(kT.value.position.z.toFixed(3)) : 0,
    heroGrounded: kCc?.ok && kCc.value.grounded ? 1 : 0,
    heroHp: kHp?.ok ? kHp.value.value : 0,
    heroStamina: kHero?.ok ? Number(kHero.value.stamina.toFixed(1)) : 0,
    heroCombo: kHero?.ok ? kHero.value.combo : 0,
    heroInvulnerable: kHurt?.ok && world.tick < kHurt.value.invulnerableUntil ? 1 : 0,
    foeHp: fHp?.ok ? fHp.value.value : 0,
    foeState: fOpp?.ok ? fOpp.value.aiState : "",
    foesAlive: arena.ok ? arena.value.foesAlive : 0,
    victory: arena.ok && arena.value.victory ? 1 : 0,
    lastDamage: arena.ok ? arena.value.lastDamage : 0,
  };
}

export default og.game({
  states: shellStates,
  resources: [Arena],
  systems: [Shell, ...og.systems.combat, HeroCombat, OpponentAI, CombatImpact, ...og.systems.cameras],
  commands: shellCommands,
  start(world) {
    og.scene.preload(world, "base/scenes/keep");
    defineCombatInputs(world);
    buildCourtyard(world);
    buildFighters(world);
    startShell(world);
  },
  ui(world) {
    mountShell(world, CombatHud);
  },
  facts: arenaFacts,
});
