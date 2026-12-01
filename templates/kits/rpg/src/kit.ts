import { og, math, defineEvent, defineResource, defineSystem, f32, str, u32, type Entity, type World } from "@origingame/engine";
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
const MANA_MAX = 100;
const MANA_REGEN_PER_SEC = 10;
const CLEAVE_RANGE = 4.0;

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
  cleaves: u32(),
  wards: u32(),
  bladeEquipped: u32(1),
  charmEquipped: u32(0),
  attack: u32(3),
  maxHealth: u32(6),
  mana: u32(100),
  conversation: u32(),
  dialogueOpen: u32(),
  bagOpen: u32(),
  ended: u32(),
  hitSeq: u32(),
  faceX: f32(),
  faceZ: f32(-1),
});

function statValue(world: World, statEntity: Entity | null, fallback: number): number {
  if (statEntity === null) return fallback;
  const s = world.get(statEntity, og.Stat);
  if (!s.ok) return fallback;
  return s.value.value > 0 ? s.value.value : s.value.base;
}

function toggleEquipmentModifier(
  world: World,
  hero: Entity,
  itemId: "blade" | "charm",
  modName: string,
  statEntity: Entity | null,
  bonus: number,
  currentlyEquipped: boolean,
): boolean {
  const existing = world.find(modName);
  if (currentlyEquipped) {
    if (existing !== null) must(world.despawn(existing));
    sound(world);
    og.assert.reachable(`${itemId} unequipped`);
    return false;
  }
  if (existing === null && statEntity !== null && bonus > 0) {
    const mod = must(world.spawn({ name: modName, parent: hero, bare: true }));
    must(world.insert(mod, og.Modifier, { stat: statEntity, op: "add", amount: bonus }));
  }
  sound(world);
  og.assert.reachable(`${itemId} equipped`);
  return true;
}

function consumeHerb(world: World, hero: Entity, r: { hitSeq: number }, hits: DamageHit[]) {
  const herb = must(og.table.row(world, "base/kit/items", "herb"));
  const hp = must(world.get(hero, og.Health));
  if (og.inventory.count(world, hero, herb) <= 0 || hp.value >= hp.max) return false;
  must(og.inventory.remove(world, hero, herb, 1));
  const rowInfo = must(og.table.get(world, herb, ItemRow));
  og.combat.heal(world, { target: hero, amount: 1 });
  const status = must(world.spawn({ parent: hero, bare: true }));
  must(world.insert(status, og.Status, {
    kind: "regen",
    stacking: "refresh",
    ticks: rowInfo.healTicks || 180,
    stacks: 1,
    maxStacks: 1,
    periodTicks: 60,
  }));
  sound(world);
  r.hitSeq++;
  const p = position(world, hero);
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

function abilityCooldownView(
  a: { charges: number; maxCharges: number; rechargeTicks: number; rechargedTicks: number; lockTicks: number; lockLeftTicks: number; cost: number } | null,
  mana: number,
) {
  if (!a) {
    return { cooldown: 0, time: "", ready: false, unaffordable: false, leftSec: 0, totalSec: 1, charges: 0, maxCharges: 0 };
  }
  const rechargeLeft = a.charges < a.maxCharges ? Math.max(0, a.rechargeTicks - a.rechargedTicks) : 0;
  let cooldown = 0;
  let time = "";
  let leftSec = 0;
  let totalSec = Math.max(1, a.rechargeTicks) / 60;
  if (a.charges === 0 && a.rechargeTicks > 0) {
    cooldown = rechargeLeft / a.rechargeTicks;
    time = `${Math.ceil(rechargeLeft / 60)}`;
    leftSec = rechargeLeft / 60;
  } else if (a.lockLeftTicks > 0 && a.lockTicks > 0) {
    cooldown = a.lockLeftTicks / a.lockTicks;
    time = `${Math.ceil(a.lockLeftTicks / 60)}`;
    leftSec = a.lockLeftTicks / 60;
    totalSec = a.lockTicks / 60;
  }
  const unaffordable = mana < a.cost;
  const ready = a.charges > 0 && a.lockLeftTicks === 0 && !unaffordable;
  return { cooldown, time, ready, unaffordable, leftSec, totalSec, charges: a.charges, maxCharges: a.maxCharges };
}

const Play = defineSystem("KitRpg", {
  state: "session",
  value: "playing",
  after: ["og.interact", "og.inventory", "og.combat", "og.abilities"],
  reads: [og.Input, og.OrbitCamera, og.FirstPersonCamera, RpgUiEvent, og.Interacted, og.PickedUp, og.Damaged, og.Died, og.AbilityUsed, og.StatusTicked, og.Attack, og.Interactor],
  writes: [Run, og.Transform, og.CharacterController, og.Container, og.ItemStack, og.Parent, og.Health, og.Hurt, og.Damaged, og.Died, og.AttackMove, og.Ability, og.AbilityUsed, og.Stat, og.Modifier, og.Status],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null || r.ended) return;

  const statAttack = world.find("kit-player/stat-attack");
  const statMaxHealth = world.find("kit-player/stat-max-health");
  const statMana = world.find("kit-player/stat-mana");
  const cleaveAbility = world.find("kit-player/ability-cleave");
  const wardAbility = world.find("kit-player/ability-ward");
  const strikeMove = world.find("kit-player/strike");

  const herb = must(og.table.row(world, "base/kit/items", "herb"));
  const bladeRow = must(og.table.get(world, must(og.table.row(world, "base/kit/items", "blade")), ItemRow));
  const charmRow = must(og.table.get(world, must(og.table.row(world, "base/kit/items", "charm")), ItemRow));
  const hits: DamageHit[] = [];

  for (const uiEvent of world.events(RpgUiEvent)) {
    if (uiEvent.action === "close-dialogue") r.dialogueOpen = 0;
    else if (uiEvent.action === "toggle-bag") r.bagOpen = r.bagOpen ? 0 : 1;
    else if (uiEvent.action === "use-item") {
      if (uiEvent.value.startsWith("herb")) {
        consumeHerb(world, hero, r, hits);
      } else if (uiEvent.value.startsWith("blade")) {
        const next = toggleEquipmentModifier(world, hero, "blade", "kit-player/mod-blade", statAttack, bladeRow.attackBonus, r.bladeEquipped > 0);
        r.bladeEquipped = next ? 1 : 0;
      } else if (uiEvent.value.startsWith("charm")) {
        const next = toggleEquipmentModifier(world, hero, "charm", "kit-player/mod-charm", statMaxHealth, charmRow.healthBonus, r.charmEquipped > 0);
        r.charmEquipped = next ? 1 : 0;
      }
    } else if (uiEvent.action === "cast-ability") {
      const targetAbility = uiEvent.value === "cleave" ? cleaveAbility : uiEvent.value === "ward" ? wardAbility : null;
      if (targetAbility !== null && og.abilities.ready(world, targetAbility)) {
        must(og.abilities.use(world, targetAbility));
      }
    }
  }

  if (actionPressed(world, "kit.bag")) {
    r.bagOpen = r.bagOpen ? 0 : 1;
    og.assert.reachable("bag toggled");
  }

  // Sync engine-computed og.Stat values (base + og.Modifier) into melee damage, max health and mana.
  const attackVal = Math.max(1, Math.round(statValue(world, statAttack, 1)));
  r.attack = attackVal;
  if (strikeMove !== null) {
    const moveComp = world.get(strikeMove, og.AttackMove);
    if (moveComp.ok && moveComp.value.damage !== attackVal) {
      must(world.set(strikeMove, og.AttackMove, { damage: attackVal }));
    }
  }

  const maxHpVal = Math.max(1, Math.round(statValue(world, statMaxHealth, 6)));
  r.maxHealth = maxHpVal;
  const hpBeforeSync = must(world.get(hero, og.Health));
  if (hpBeforeSync.max !== maxHpVal && !hpBeforeSync.dead) {
    const delta = maxHpVal - hpBeforeSync.max;
    const nextHp = clamp(delta > 0 ? hpBeforeSync.value + delta : hpBeforeSync.value, 1, maxHpVal);
    must(world.set(hero, og.Health, { max: maxHpVal, value: nextHp }));
  }

  if (statMana !== null && time.scaledDt > 0) {
    const manaComp = world.get(statMana, og.Stat);
    if (manaComp.ok && manaComp.value.base < MANA_MAX) {
      const regened = Math.min(MANA_MAX, manaComp.value.base + MANA_REGEN_PER_SEC * time.scaledDt);
      must(world.set(statMana, og.Stat, { base: regened }));
    }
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

  // Handle og.AbilityUsed events from ability-cleave and ability-ward (owner resolved from og.Parent).
  const guardian = world.find("guardian");
  const at = position(world, hero);
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner !== hero) continue;
    if (used.ability === cleaveAbility) {
      r.cleaves++;
      sound(world);
      og.camera.shake(world, 0.24);
      og.assert.reachable("cleave cast");
      if (guardian !== null) {
        const g = position(world, guardian);
        const dx = g.x - at.x;
        const dy = rigMeta.is2d ? g.y - at.y : g.z - at.z;
        if (math.sqrt(dx * dx + dy * dy) <= CLEAVE_RANGE) {
          const cleaveDamage = Math.max(2, Math.round(attackVal * 1.5));
          og.combat.damage(world, { target: guardian, amount: cleaveDamage, source: hero });
        }
      }
    } else if (used.ability === wardAbility) {
      r.wards++;
      sound(world);
      og.assert.reachable("ward cast");
      const hpNow = must(world.get(hero, og.Health));
      if (hpNow.value < hpNow.max) {
        og.combat.heal(world, { target: hero, amount: 1 });
        r.hitSeq++;
        hits.push({
          id: `ward-heal-${r.hitSeq}`,
          entity: 0,
          at: `${at.x.toFixed(2)} ${(at.y + 0.95).toFixed(2)} ${at.z.toFixed(2)}`,
          amount: 1,
          kind: "heal",
        });
      }
      // Spawn a periodic heal-over-time Status carrying a temporary +1 attack Modifier child.
      const wardStatus = must(world.spawn({ parent: hero, bare: true }));
      must(world.insert(wardStatus, og.Status, {
        kind: "ward",
        stacking: "refresh",
        ticks: 180,
        stacks: 1,
        maxStacks: 1,
        periodTicks: 60,
      }));
      if (statAttack !== null) {
        const buff = must(world.spawn({ parent: wardStatus, bare: true }));
        must(world.insert(buff, og.Modifier, { stat: statAttack, op: "add", amount: 1 }));
      }
    }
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

  // Periodic heal-over-time ticks from og.Status (Silver Herb regen or Vital Ward).
  for (const tick of world.events(og.StatusTicked)) {
    if (tick.target === hero && (tick.kind === "regen" || tick.kind === "ward")) {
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
      kind: dmg.amount >= 3 ? "crit" : "",
    });
  }
  for (const death of world.events(og.Died)) {
    if (death.entity === guardian) {
      must(world.despawn(death.entity));
      sound(world);
    }
  }

  // Guardian pursues the player once the quest starts and the player leaves the plaza.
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
        score: r.gathered * 100 + r.guardianHits * 50 + (r.cleaves + r.wards) * 25,
        best: r.gathered * 100 + r.guardianHits * 50 + (r.cleaves + r.wards) * 25,
        stats: [
          { id: "herbs", name: "kit.rpg.stat.herbs", value: r.gathered, best: true },
          { id: "heals", name: "kit.rpg.stat.heals", value: r.regenTicks, best: false },
          { id: "hits", name: "kit.rpg.stat.hits", value: r.guardianHits, best: false },
          { id: "cleaves", name: "kit.rpg.stat.cleaves", value: r.cleaves + r.wards, best: false },
        ],
      });
    } else if (r.quest === 1) {
      r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "remind" }));
      r.dialogueOpen = 1;
    }
  }

  if (actionPressed(world, "kit.heal")) {
    consumeHerb(world, hero, r, hits);
  }

  r.herbs = og.inventory.count(world, hero, herb);
  const hpComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(hpComp.value));
  const healthMax = Math.max(1, Math.round(hpComp.max || maxHpVal));
  const manaNow = Math.max(0, Math.min(MANA_MAX, Math.round(statValue(world, statMana, MANA_MAX))));
  r.mana = manaNow;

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
    const id = rowName.value.id;
    const equipped = (id === "blade" && r.bladeEquipped > 0) || (id === "charm" && r.charmEquipped > 0);
    bagItems.push({
      id: `${id}-${stack.value.slot}`,
      nameKey: rowInfo.value.nameKey,
      icon: rowInfo.value.icon,
      count: stack.value.count,
      rarity: rowInfo.value.rarity,
      equipped,
      fresh: false,
      locked: false,
      broken: false,
    });
  }

  const cleaveComp = cleaveAbility !== null ? world.get(cleaveAbility, og.Ability) : null;
  const wardComp = wardAbility !== null ? world.get(wardAbility, og.Ability) : null;
  const cleaveUi = abilityCooldownView(cleaveComp?.ok ? cleaveComp.value : null, manaNow);
  const wardUi = abilityCooldownView(wardComp?.ok ? wardComp.value : null, manaNow);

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
    vitals: { name: "Wayfarer", portrait: 0, level: 1, health, healthMax, mana: manaNow, manaMax: MANA_MAX, plate: "large", down: health === 0 },
    skillSlots: [
      {
        id: "heal",
        nameKey: "kit.rpg.skill.heal",
        icon: 0,
        glyph: "potion",
        key: og.input.glyph(world, "kit.heal")?.text ?? "F",
        kind: "item",
        cooldown: 0,
        time: "",
        count: r.herbs,
        ready: r.herbs > 0 && health < healthMax,
        unaffordable: r.herbs === 0 || health >= healthMax,
        reasonKey: r.herbs === 0 ? "kit.rpg.reason.noHerbs" : health >= healthMax ? "kit.rpg.reason.fullHp" : "",
        charges: 0,
        chargesMax: 0,
        charge: 0,
      },
      {
        id: "strike",
        nameKey: "kit.rpg.skill.strike",
        icon: 0,
        glyph: "sword",
        key: og.input.glyph(world, "kit.attack")?.text ?? "J",
        kind: "skill",
        cooldown: 0,
        time: "",
        count: 0,
        ready: true,
        unaffordable: false,
        reasonKey: "",
        charges: 0,
        chargesMax: 0,
        charge: 0,
      },
      {
        id: "cleave",
        nameKey: "kit.rpg.skill.cleave",
        icon: 0,
        glyph: "bolt",
        key: og.input.glyph(world, "kit.cleave")?.text ?? "Q",
        kind: "skill",
        cooldown: cleaveUi.cooldown,
        time: cleaveUi.time,
        count: 0,
        ready: cleaveUi.ready,
        unaffordable: cleaveUi.unaffordable,
        reasonKey: cleaveUi.unaffordable ? "kit.rpg.reason.noMana" : "",
        charges: cleaveUi.charges,
        chargesMax: cleaveUi.maxCharges,
        charge: 0,
      },
      {
        id: "ward",
        nameKey: "kit.rpg.skill.ward",
        icon: 0,
        glyph: "shield",
        key: og.input.glyph(world, "kit.ward")?.text ?? "R",
        kind: "skill",
        cooldown: wardUi.cooldown,
        time: wardUi.time,
        count: 0,
        ready: wardUi.ready,
        unaffordable: wardUi.unaffordable,
        reasonKey: wardUi.unaffordable ? "kit.rpg.reason.noMana" : "",
        charges: 0,
        chargesMax: 0,
        charge: 0,
      },
      {
        id: "bag",
        nameKey: "kit.rpg.skill.bag",
        icon: 0,
        glyph: "bag",
        key: og.input.glyph(world, "kit.bag")?.text ?? "I",
        kind: "skill",
        cooldown: 0,
        time: "",
        count: bagItems.length,
        ready: true,
        unaffordable: false,
        reasonKey: "",
        charges: 0,
        chargesMax: 0,
        charge: 0,
      },
    ],
    cleaveTouch: {
      left: cleaveUi.leftSec,
      total: cleaveUi.totalSec,
      charges: cleaveUi.charges,
      max: cleaveUi.maxCharges,
      disabled: !cleaveUi.ready,
    },
    wardTouch: {
      left: wardUi.leftSec,
      total: wardUi.totalSec,
      charges: wardUi.charges,
      max: wardUi.maxCharges,
      disabled: !wardUi.ready,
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
      { name: "kit.cleave", label: "Arcane Cleave", bindings: [{ control: "KeyQ" }, { control: "Digit1" }, { control: "pad.rightBumper" }], bufferTicks: 8 },
      { name: "kit.ward", label: "Vital Ward", bindings: [{ control: "KeyR" }, { control: "Digit2" }, { control: "pad.b" }], bufferTicks: 8 },
      { name: "kit.heal", label: "Heal", bindings: [{ control: "KeyF" }, { control: "Space" }, { control: "pad.leftBumper" }] },
      { name: "kit.bag", label: "Satchel", bindings: [{ control: "KeyI" }, { control: "Tab" }, { control: "pad.back" }] },
    ]);
    rpgHud(world);
    must(og.table.load(world, "base/kit/items", ItemRow));
    must(og.story.load(world, "base/kit/quest"));
    must(og.story.load(world, "base/kit/dialogue"));

    const hero = world.find("kit-player")!;
    // Populate starter gear in satchel: Iron Blade starts equipped (via prefab mod-blade); Vitality Charm starts unequipped.
    const blade = must(og.table.row(world, "base/kit/items", "blade"));
    const charm = must(og.table.row(world, "base/kit/items", "charm"));
    must(og.inventory.add(world, hero, blade, 1));
    must(og.inventory.add(world, hero, charm, 1));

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
    rpg_equip: (world: World, args: readonly string[]) => sendRpgUi(world, "use-item", args[0] ?? ""),
    rpg_cast: (world: World, args: readonly string[]) => sendRpgUi(world, "cast-ability", args[0] ?? ""),
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const cleaveEntity = world.find("kit-player/ability-cleave");
    const cleave = cleaveEntity !== null ? world.get(cleaveEntity, og.Ability) : null;
    return {
      quest: r.quest,
      herbs: r.herbs,
      swings: r.swings,
      cleaves: r.cleaves,
      wards: r.wards,
      cleaveCharges: cleave?.ok ? cleave.value.charges : 0,
      attack: r.attack,
      maxHealth: r.maxHealth,
      mana: r.mana,
      bladeEquipped: r.bladeEquipped,
      charmEquipped: r.charmEquipped,
      regenTicks: r.regenTicks,
      bagOpen: r.bagOpen,
      health: Math.round(must(world.get(hero, og.Health)).value),
      ended: r.ended,
    };
  },
};
