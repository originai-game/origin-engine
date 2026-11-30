import { og, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, position, move, clamp, held, pressed, hud, sound, red } from "./kit-support.ts";
import { HerbItem } from "./schema/items.ts";
import { rpgHud } from "./hud-state.ts";
export { HerbItem } from "./schema/items.ts";

const Run = defineResource("RpgRun", { quest: u32(), herbs: u32(), gathered: u32(), health: u32(5), hitIn: f32(), conversation: u32(), ended: u32() });
const Play = defineSystem("KitRpg", {
  state: "session", value: "playing", after: ["og.interact", "og.inventory"],
  reads: [og.Input, og.Interacted], writes: [Run, og.Transform, og.Sprite, og.Interactable, og.Container, og.ItemStack, og.Parent],
}, (_q, time, world) => {
  const r = must(world.resource(Run)), hero = world.find("kit-player")!, guardian = world.find("guardian")!;
  if (r.ended) return;
  const herb = must(og.table.row(world, "base/kit/items", "herb"));
  const p = position(world, hero), speed = 4 * time.dt;
  move(world, hero, clamp(p.x + (held(world, "right") - held(world, "left")) * speed, -9, 9), clamp(p.y + (held(world, "up") - held(world, "down")) * speed, -5, 5));
  const at = position(world, hero), g = position(world, guardian);
  if (r.quest && at.x * at.x + at.y * at.y > 4) {
    const dx = at.x - g.x, dy = at.y - g.y, d = Math.sqrt(dx * dx + dy * dy);
    if (d > 0.01) move(world, guardian, g.x + dx / d * time.dt * 1.6, g.y + dy / d * time.dt * 1.6);
    r.hitIn = Math.max(0, r.hitIn - time.dt);
    if (d < 0.8 && r.hitIn === 0) { r.health--; r.hitIn = 1.2; }
  }
  // Focus, range and buffered presses are supplied by the named interact mechanism.
  for (const event of world.events(og.Interacted)) {
    if (event.interactor !== hero) continue;
    if (event.target === world.find("healer")) {
      if (!r.quest) {
        must(og.story.startQuest(world, "kit-heal"));
        r.quest = 1; r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "request" }));
        og.assert.reachable("quest accepted");
      } else if (og.inventory.count(world, hero, herb) >= 3) {
        must(og.inventory.remove(world, hero, herb, 3));
        og.story.progress(world, "kit-heal", "deliver", 1);
        r.quest = 2; r.ended = 1;
        r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "thanks" }));
        og.assert.reachable("quest completed");
      }
    } else if (r.quest === 1) {
      // Only the five project-owned interactive herb instances can grant an item.
      for (let i = 0; i < 5; i++) if (event.target === world.find(`herb-${i}`)) {
        must(og.inventory.add(world, hero, herb, 1));
        // Harvest the plant without destroying the interact system's current
        // focus; it selects a new target on its next tick.
        must(world.set(event.target, og.Interactable, { disabled: true }));
        must(world.set(event.target, og.Sprite, { opacity: 0 }));
        r.gathered++; sound(world);
        og.assert.reachable("herb gathered"); break;
      }
    }
  }
  // Herbs are both a quest item and a consumable; spending too many can lose the quest.
  if (pressed(world, "act") && og.inventory.count(world, hero, herb) > 0 && r.health < 5) {
    must(og.inventory.remove(world, hero, herb, 1)); r.health = Math.min(5, r.health + 2); sound(world);
  }
  r.herbs = og.inventory.count(world, hero, herb);
  if (!r.health || (r.gathered === 5 && r.herbs < 3 && r.quest === 1)) {
    r.ended = 2; must(og.story.failQuest(world, "kit-heal"));
  }
  const dialogue = r.conversation ? og.story.view(world, r.conversation)?.text ?? "" : "";
  const quest = r.quest ? og.story.quest(world, "kit-heal") : null;
  must(rpgHud(world).set({
    vitals: { name: "Herbalist", portrait: 0, level: 1, health: r.health, healthMax: 5, mana: 0, manaMax: 0, plate: "large", down: !r.health },
    skills: { slots: [
      { id: "heal", name: "Consume herb to heal", icon: 0, glyph: "potion", key: "Space", kind: "skill", cooldown: 0, time: "", count: r.herbs,
        ready: r.herbs > 0 && r.health < 5 && !r.ended, unaffordable: !r.herbs || r.health === 5 || !!r.ended, reason: !r.herbs ? "No herbs" : r.health === 5 ? "Full health" : "", charges: 0, chargesMax: 0, charge: 0 },
      { id: "interact", name: "Talk or gather", icon: 0, glyph: "hand", key: "E", kind: "skill", cooldown: 0, time: "", count: 0,
        ready: !r.ended, unaffordable: !!r.ended, reason: "", charges: 0, chargesMax: 0, charge: 0 },
    ] },
  }));
  must(hud(world).set(`${r.ended === 1 ? "The village is healed. Quest complete!" : r.ended === 2 ? "The expedition failed. New game to retry." : `RPG · Health ${r.health}/5 · Herbs ${r.herbs}/3\nWASD move · E interact · Space spends one herb to heal`}\n${quest?.title ?? "Find the gold healer"}\n${dialogue}`));
});
export const kit = {
  resources: [Run], systems: [...og.systems.interact, ...og.systems.inventory, Play],
  start(world: World) {
    setup(world);
    rpgHud(world);
    must(og.table.load(world, "base/kit/items", HerbItem));
    must(og.story.load(world, "base/kit/quest"));
    must(og.story.load(world, "base/kit/dialogue"));
    rect(world, "guardian", 0, 5, 1, 1, red);
  },
  commands: {},
  facts(world: World) { const r = must(world.resource(Run)); return { quest: r.quest, herbs: r.herbs, health: r.health, ended: r.ended }; },
};
