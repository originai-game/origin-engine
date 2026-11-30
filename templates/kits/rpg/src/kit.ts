import { og, math, defineEvent, defineResource, defineSystem, f32, str, u32, type World } from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { must, clamp, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { actionPressed, registerRigInput } from "./rig/input.ts";
import { attachRigCamera, rigCameraSystems, rigMeta, rigMoveDirection } from "./rig/rig.ts";
import { ItemRow } from "./schema/items.ts";
import { rpgHud, type RpgBagItem } from "./hud-state.ts";

export { ItemRow } from "./schema/items.ts";

const HERB_GOAL = 3;
const MOVE_SPEED = 4.6;
const GUARDIAN_SPEED = 1.9;

const RpgUiEvent = defineEvent("RpgUiEvent", { action: str(32), value: str(64) });

export function sendRpgUi(world: World, action: string, value = "") {
  must(og.input.intent(world, RpgUiEvent, { action, value }));
}

const Run = defineResource("RpgRun", {
  quest: u32(),
  herbs: u32(),
  gathered: u32(),
  regenTicks: u32(),
  guardianHits: u32(),
  swings: u32(),
  lastSwing: u32(),
  conversation: u32(),
  dialogueOpen: u32(),
  bagOpen: u32(),
  ended: u32(),
  hitSeq: u32(),
  faceX: f32(),
  faceZ: f32(-1),
});

function consumeHerb(world: World, hero: number, r: { regenTicks: number; hitSeq: number }, hits: DamageHit[]) {
  const herb = must(og.table.row(world, "base/kit/items", "herb"));
  const hp = must(world.get(hero as never, og.Health));
  if (og.inventory.count(world, hero as never, herb) <= 0 || hp.value >= hp.max) return false;
  must(og.inventory.remove(world, hero as never, herb, 1));
  og.combat.heal(world, { target: hero as never, amount: 1 });
  const status = must(world.spawn({ parent: hero as never, bare: true }));
  must(world.insert(status, og.Status, {
    kind: "regen",
    stacking: "refresh",
    ticks: 180,
    stacks: 1,
    maxStacks: 1,
    periodTicks: 60,
  }));
  sound(world);
  r.hitSeq++;
  const p = position(world, hero as never);
  hits.push({
    id: `heal-${r.hitSeq}`,
    entity: 0,
    at: `${p.x.toFixed(2)} ${(p.y + 0.9).toFixed(2)} ${p.z.toFixed(2)}`,
    amount: 1,
    kind: "heal",
  });
  og.assert.reachable("herb consumed");
  return true;
}

const Play = defineSystem("KitRpg", {
  state: "session",
  value: "playing",
  after: ["og.interact", "og.inventory", "og.combat", "og.abilities"],
  reads: [og.Input, og.OrbitCamera, og.FirstPersonCamera, RpgUiEvent, og.Interacted, og.PickedUp, og.Damaged, og.Died, og.StatusTicked, og.Attack, og.Interactor],
  writes: [Run, og.Transform, og.CharacterController, og.Container, og.ItemStack, og.Parent, og.Health, og.Hurt, og.Damaged, og.Died, og.Status],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  const herb = must(og.table.row(world, "base/kit/items", "herb"));
  const hits: DamageHit[] = [];

  for (const uiEvent of world.events(RpgUiEvent)) {
    if (uiEvent.action === "close-dialogue") r.dialogueOpen = 0;
    else if (uiEvent.action === "toggle-bag") r.bagOpen = r.bagOpen ? 0 : 1;
    else if (uiEvent.action === "use-item" && uiEvent.value.startsWith("herb")) {
      consumeHerb(world, hero as number, r, hits);
    }
  }

  if (actionPressed(world, "kit.bag")) {
    r.bagOpen = r.bagOpen ? 0 : 1;
    og.assert.reachable("bag toggled");
  }

  // Movement via active spatial rig.
  const move = r.dialogueOpen ? { x: 0, y: 0, z: 0 } : rigMoveDirection(world, hero);
  if (rigMeta.is2d) {
    const p = position(world, hero);
    const nx = clamp(p.x + move.x * MOVE_SPEED * time.scaledDt, -9.8, 9.8);
    const ny = clamp(p.y + move.y * MOVE_SPEED * time.scaledDt, -6.8, 6.8);
    must(world.set(hero, og.Transform, { position: { x: nx, y: ny, z: 0 } }));
    if (Math.abs(move.x) + Math.abs(move.y) > 0.1) {
      const len = math.sqrt(move.x * move.x + move.y * move.y) || 1;
      const blade = world.find("kit-player/blade");
      if (blade !== null) {
        must(world.set(blade, og.Transform, { position: { x: (move.x / len) * 0.95, y: (move.y / len) * 0.95, z: 0 } }));
      }
    }
  } else {
    must(world.set(hero, og.CharacterController, {
      move: { x: move.x * MOVE_SPEED, y: 0, z: move.z * MOVE_SPEED },
      jump: false,
    }));
    if (Math.abs(move.x) + Math.abs(move.z) > 0.1) {
      r.faceX = move.x;
      r.faceZ = move.z;
      must(world.set(hero, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.faceX, -r.faceZ)),
      }));
    }
  }

  // Track melee swings from prefab og.Attack.
  const attack = world.get(hero, og.Attack);
  if (attack.ok && attack.value.swing > r.lastSwing) {
    r.lastSwing = attack.value.swing;
    r.swings++;
    sound(world);
    og.assert.reachable("rpg melee swung");
  }

  // Track pickups gathered automatically into og.Container via og.Collector.
  for (const picked of world.events(og.PickedUp)) {
    if (picked.collector === hero) {
      r.gathered += picked.count;
      sound(world);
      if (r.quest === 1) og.story.progress(world, "kit-heal", "herbs", picked.count);
      og.assert.reachable("herb gathered");
    }
  }

  // Periodic heal-over-time ticks from og.Status.
  for (const tick of world.events(og.StatusTicked)) {
    if (tick.target === hero && tick.kind === "regen") {
      og.combat.heal(world, { target: hero, amount: 1 });
      r.regenTicks++;
      r.hitSeq++;
      const p = position(world, hero);
      hits.push({
        id: `regen-${r.hitSeq}`,
        entity: 0,
        at: `${p.x.toFixed(2)} ${(p.y + 1.0).toFixed(2)} ${p.z.toFixed(2)}`,
        amount: 1,
        kind: "heal",
      });
      og.assert.reachable("regen ticked");
    }
  }

  // Combat feedback and guardian defeat.
  const guardian = world.find("guardian");
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    if (dmg.target === guardian) {
      r.guardianHits++;
      og.time.hitStop(world, 3);
      og.camera.shake(world, 0.2);
    } else if (dmg.target === hero) {
      og.camera.shake(world, 0.3);
    }
    hits.push({
      id: `dmg-${r.hitSeq}`,
      entity: 0,
      at: `${p.x.toFixed(2)} ${(p.y + 1.0).toFixed(2)} ${p.z.toFixed(2)}`,
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 2 ? "crit" : "",
    });
  }
  for (const death of world.events(og.Died)) {
    if (death.entity === guardian) {
      must(world.despawn(death.entity));
      sound(world);
    }
  }

  // Guardian pursues the player once the quest starts and the player leaves the plaza.
  const at = position(world, hero);
  if (guardian !== null && r.quest === 1) {
    const g = position(world, guardian);
    const inGarden = rigMeta.is2d ? at.y > 0.5 : at.z < -0.5;
    if (inGarden) {
      if (rigMeta.is2d) {
        const dx = at.x - g.x, dy = at.y - g.y;
        const dist = math.sqrt(dx * dx + dy * dy);
        if (dist > 0.1) {
          must(world.set(guardian, og.Transform, {
            position: { x: g.x + (dx / dist) * GUARDIAN_SPEED * time.scaledDt, y: g.y + (dy / dist) * GUARDIAN_SPEED * time.scaledDt, z: 0 },
          }));
        }
        if (dist < 0.95) og.combat.damage(world, { target: hero, amount: 1, source: guardian });
      } else {
        const dx = at.x - g.x, dz = at.z - g.z;
        const dist = math.sqrt(dx * dx + dz * dz);
        if (dist > 0.1) {
          must(world.set(guardian, og.Transform, {
            position: { x: g.x + (dx / dist) * GUARDIAN_SPEED * time.scaledDt, y: g.y, z: g.z + (dz / dist) * GUARDIAN_SPEED * time.scaledDt },
          }));
        }
        if (dist < 1.1) og.combat.damage(world, { target: hero, amount: 1, source: guardian });
      }
    }
  }

  // Healer interaction drives quest acceptance, reminders, and completion.
  const healer = world.find("healer");
  for (const event of world.events(og.Interacted)) {
    if (event.interactor !== hero || event.target !== healer) continue;
    if (!r.quest) {
      must(og.story.startQuest(world, "kit-heal"));
      const existing = og.inventory.count(world, hero, herb);
      if (existing > 0) og.story.progress(world, "kit-heal", "herbs", existing);
      r.quest = 1;
      r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "request" }));
      r.dialogueOpen = 1;
      og.assert.reachable("quest accepted");
    } else if (r.quest === 1 && og.inventory.count(world, hero, herb) >= HERB_GOAL) {
      must(og.inventory.remove(world, hero, herb, HERB_GOAL));
      og.story.progress(world, "kit-heal", "deliver", 1);
      r.quest = 2;
      r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "thanks" }));
      r.dialogueOpen = 1;
      r.ended = 1;
      og.assert.reachable("quest completed");
      const hp = must(world.get(hero, og.Health));
      finishKitRun(world, {
        won: true,
        title: "kit.rpg.victory",
        grade: hp.value >= hp.max ? "S" : "A",
        score: r.gathered * 100 + r.guardianHits * 50,
        best: r.gathered * 100 + r.guardianHits * 50,
        stats: [
          { id: "herbs", name: "kit.rpg.stat.herbs", value: r.gathered, best: true },
          { id: "heals", name: "kit.rpg.stat.heals", value: r.regenTicks, best: false },
          { id: "hits", name: "kit.rpg.stat.hits", value: r.guardianHits, best: false },
        ],
      });
    } else if (r.quest === 1) {
      r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "remind" }));
      r.dialogueOpen = 1;
    }
  }

  if (actionPressed(world, "kit.heal")) {
    consumeHerb(world, hero as number, r, hits);
  }

  r.herbs = og.inventory.count(world, hero, herb);
  const hpComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(hpComp.value));
  const healthMax = Math.max(1, Math.round(hpComp.max || 6));

  if (health <= 0 && !r.ended) {
    r.ended = 2;
    if (r.quest === 1) must(og.story.failQuest(world, "kit-heal"));
    finishKitRun(world, {
      won: false,
      title: "kit.rpg.defeat",
      grade: "",
      score: r.gathered * 100,
      best: r.gathered * 100,
      stats: [
        { id: "herbs", name: "kit.rpg.stat.herbs", value: r.gathered, best: false },
      ],
    });
  }

  // Build live RpgBackpack items from ECS og.Container slots.
  const bagItems: RpgBagItem[] = [];
  for (const slotEntity of og.inventory.slots(world, hero)) {
    const stack = world.get(slotEntity, og.ItemStack);
    if (!stack.ok || stack.value.count === 0) continue;
    const rowInfo = og.table.get(world, stack.value.item, ItemRow);
    const rowName = og.table.name(world, stack.value.item);
    if (!rowInfo.ok || !rowName.ok) continue;
    bagItems.push({
      id: `${rowName.value.id}-${stack.value.slot}`,
      nameKey: rowInfo.value.nameKey,
      icon: rowInfo.value.icon,
      count: stack.value.count,
      rarity: rowInfo.value.rarity,
      equipped: rowName.value.id === "blade",
      fresh: false,
      locked: rowName.value.id === "blade",
      broken: false,
    });
  }

  const interactor = world.get(hero, og.Interactor);
  const focus = interactor.ok ? interactor.value.focus : 0;
  const line = r.conversation ? og.story.view(world, r.conversation)?.text ?? "" : "";

  const questSteps = r.quest === 0
    ? [{ id: "talk", textKey: "kit.rpg.quest.talk", done: false, tag: "" }]
    : [
        { id: "forage", textKey: "kit.rpg.quest.forage", done: r.herbs >= HERB_GOAL || r.quest === 2, tag: `${Math.min(r.herbs, HERB_GOAL)} / ${HERB_GOAL}` },
        { id: "deliver", textKey: "kit.rpg.quest.deliver", done: r.quest === 2, tag: "" },
      ];

  must(rpgHud(world).update((prev) => ({
    vitals: { name: "Wayfarer", portrait: 0, level: 1, health, healthMax, mana: 0, manaMax: 0, plate: "large", down: health === 0 },
    skills: {
      slots: [
        {
          id: "heal",
          name: "Herb Regen",
          icon: 0,
          glyph: "potion",
          key: og.input.glyph(world, "kit.heal")?.text ?? "F",
          kind: "item",
          cooldown: 0,
          time: "",
          count: r.herbs,
          ready: r.herbs > 0 && health < healthMax,
          unaffordable: r.herbs === 0 || health >= healthMax,
          reason: r.herbs === 0 ? "No herbs" : health >= healthMax ? "Full" : "",
          charges: 0,
          chargesMax: 0,
          charge: 0,
        },
        {
          id: "strike",
          name: "Strike",
          icon: 0,
          glyph: "sword",
          key: og.input.glyph(world, "kit.attack")?.text ?? "J",
          kind: "skill",
          cooldown: 0,
          time: "",
          count: 0,
          ready: true,
          unaffordable: false,
          reason: "",
          charges: 0,
          chargesMax: 0,
          charge: 0,
        },
        {
          id: "bag",
          name: "Satchel",
          icon: 0,
          glyph: "bag",
          key: og.input.glyph(world, "kit.bag")?.text ?? "I",
          kind: "skill",
          cooldown: 0,
          time: "",
          count: bagItems.length,
          ready: true,
          unaffordable: false,
          reason: "",
          charges: 0,
          chargesMax: 0,
          charge: 0,
        },
      ],
    },
    questNameKey: "kit.rpg.quest.title",
    questSteps,
    conversation: {
      open: r.dialogueOpen > 0 && line !== "",
      speakerKey: "kit.rpg.healer.name",
      line,
    },
    prompt: {
      visible: focus !== 0 && focus === healer,
      entity: focus as number,
      verbKey: "kit.rpg.prompt.talk",
      nameKey: "kit.rpg.healer.name",
    },
    bagOpen: r.bagOpen > 0,
    bagItems,
    hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
  })));
});

export const kit = {
  resources: [Run],
  systems: [...rigCameraSystems, ...og.systems.interact, ...og.systems.inventory, ...og.systems.combat, ...og.systems.abilities, Play],
  start(world: World) {
    registerRigInput(world, [
      { name: "kit.interact", label: "Interact", bindings: [{ control: "KeyE" }, { control: "pad.y" }] },
      { name: "kit.attack", label: "Strike", bindings: [{ control: "KeyJ" }, { control: "mouse.left" }, { control: "pad.x" }], bufferTicks: 8 },
      { name: "kit.heal", label: "Heal", bindings: [{ control: "KeyF" }, { control: "Space" }, { control: "pad.leftBumper" }] },
      { name: "kit.bag", label: "Satchel", bindings: [{ control: "KeyI" }, { control: "Tab" }, { control: "pad.back" }] },
    ]);
    rpgHud(world);
    must(og.table.load(world, "base/kit/items", ItemRow));
    must(og.story.load(world, "base/kit/quest"));
    must(og.story.load(world, "base/kit/dialogue"));

    const hero = world.find("kit-player")!;
    // Equip a starter Iron Blade in the satchel so RpgBackpack is populated from tick 0.
    const blade = must(og.table.row(world, "base/kit/items", "blade"));
    must(og.inventory.add(world, hero, blade, 1));

    attachRigCamera(world, hero, {
      height: 14,
      distance: 7.2,
      polar: 1.15,
      shoulderX: 0,
      shoulderY: 0.25,
      offset: { x: 0, y: 13.5, z: 11.5 },
      lookOffset: { x: 0, y: 0.6, z: 0 },
    });
  },
  commands: {
    rpg_close_dialogue: (world: World) => sendRpgUi(world, "close-dialogue"),
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    return {
      quest: r.quest,
      herbs: r.herbs,
      swings: r.swings,
      bagOpen: r.bagOpen,
      health: Math.round(must(world.get(hero, og.Health)).value),
      ended: r.ended,
    };
  },
};
