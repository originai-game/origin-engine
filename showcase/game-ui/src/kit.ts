import { og, math, defineEvent, defineResource, defineSystem, f32, str, u32, type Color, type Entity, type TableRow, type Value, type World } from "@origingame/engine";
import type { OverheadBar } from "@origingame/engine/ui/components/world/overhead-bars.tsx";
import {
  must,
  clamp,
  position,
  playSfx,
  spawnVfx,
  formatWorldPoint,
  pushDamageNumber,
  stepDamageNumbers,
  type PushDamageNumberInput,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { actionPressed, registerRigInput } from "./rig/input.ts";
import {
  attachRigCamera,
  rigCameraSystems,
  rigMeta,
  rigMoveDirection,
  rigSetCameraEnabled,
  rigUpdatePointerLock,
} from "./rig/rig.ts";
import { ItemRow } from "./schema/items.ts";
import { OFFERS, STARTING_GOLD } from "./catalogue.ts";
import { rpgHud, type RpgBagItem, type RpgBuffState, type RpgConversationReply } from "./hud-state.ts";

export { ItemRow } from "./schema/items.ts";

const HERB_GOAL = 3;
const MOVE_SPEED = 4.6;
const MANA_MAX = 100;
const MANA_REGEN_PER_SEC = 10;
const CLEAVE_RANGE = 4.0;
const GUARDIAN_STRIKE_RANGE = 2.35;
const GUARDIAN_TELEGRAPH_TICKS = 33;
const LEVEL_XP_GOAL = 100;

const RpgUiEvent = defineEvent("RpgUiEvent", { action: str(32), value: str(64) });

export function sendRpgUi(world: World, action: string, value = "") {
  must(og.input.intent(world, RpgUiEvent, { action, value }));
}

const Run = defineResource("RpgRun", {
  quest: u32(),
  herbs: u32(),
  elixirs: u32(),
  gathered: u32(),
  regenTicks: u32(),
  guardianHits: u32(),
  guardianDefeated: u32(),
  guardianTelegraphs: u32(),
  guardianTelegraphTicks: u32(),
  guardianStrikes: u32(),
  aiDetections: u32(),
  aiNavPlans: u32(),
  elixirDropped: u32(),
  elixirUsed: u32(),
  healerGift: u32(),
  xp: u32(),
  level: u32(1),
  swings: u32(),
  lastSwing: u32(),
  cleaves: u32(),
  wards: u32(),
  bladeEquipped: u32(1),
  bucklerEquipped: u32(0),
  gold: u32(0),
  shopOpen: u32(),
  boughtSeq: u32(),
  boughtRow: u32(),
  charmEquipped: u32(0),
  attack: u32(3),
  maxHealth: u32(6),
  mana: u32(100),
  conversation: u32(),
  dialogueOpen: u32(),
  pendingVictory: u32(),
  bagOpen: u32(),
  ended: u32(),
  hitSeq: u32(),
  faceX: f32(),
  faceZ: f32(-1),
});

function build2dGardenGrid(world: World) {
  const width = 44;
  const height = 32;
  const cellSize = 0.5;
  const originX = -11;
  const originY = -8;
  const costs = new Uint8Array(width * height);
  costs.fill(1);
  for (let row = 0; row < height; row++) {
    for (let col = 0; col < width; col++) {
      if (col <= 1 || col >= width - 2 || row <= 1 || row >= height - 2) {
        costs[row * width + col] = 0;
      }
    }
  }
  return must(og.nav.grid(world, {
    width,
    height,
    cellSize,
    origin: { x: originX, y: originY },
    costs,
  }));
}

function statValue(world: World, statEntity: Entity | null, fallback: number): number {
  if (statEntity === null) return fallback;
  const s = world.get(statEntity, og.Stat);
  if (!s.ok) return fallback;
  return s.value.value > 0 ? s.value.value : s.value.base;
}

function resolveItemId(raw: string): string {
  return raw.replace(/-\d+$/, "");
}

function toggleEquipmentModifier(
  world: World,
  hero: Entity,
  itemId: string,
  modName: string,
  statEntity: Entity | null,
  bonus: number,
  currentlyEquipped: boolean,
): boolean {
  const existing = world.find(modName);
  if (currentlyEquipped) {
    if (existing !== null) must(world.despawn(existing));
    playSfx(world, "ui", { pitch: 0.9 });
    og.assert.reachable(`${itemId} unequipped`);
    return false;
  }
  if (existing === null && statEntity !== null && bonus > 0) {
    const mod = must(world.spawn({ name: modName, parent: hero, bare: true }));
    must(world.insert(mod, og.Modifier, { stat: statEntity, op: "add", amount: bonus }));
  }
  playSfx(world, "ui", { pitch: 1.1 });
  og.assert.reachable(`${itemId} equipped`);
  return true;
}

const rgba = (r: number, g: number, b: number): Color => ({ r, g, b });

function consumeItem(
  world: World,
  hero: Entity,
  itemId: string,
  itemHandle: TableRow,
  healTicks: number,
  r: { hitSeq: number; elixirUsed: number },
  hits: PushDamageNumberInput[],
): boolean {
  const hp = must(world.get(hero, og.Health));
  if (og.inventory.count(world, hero, itemHandle) <= 0 || hp.value >= hp.max) return false;
  must(og.inventory.remove(world, hero, itemHandle, 1));
  const isElixir = itemId === "elixir";
  const healAmount = isElixir ? 3 : 1;
  og.combat.heal(world, { target: hero, amount: healAmount });
  const status = must(world.spawn({ parent: hero, bare: true }));
  must(world.insert(status, og.Status, {
    kind: "regen",
    stacking: "refresh",
    ticks: healTicks || (isElixir ? 240 : 180),
    stacks: 1,
    maxStacks: 1,
    periodTicks: 60,
  }));
  const p = position(world, hero);
  playSfx(world, "shield", { pitch: isElixir ? 1.18 : 1.04 });
  spawnVfx(world, "burst-ring", { x: p.x, y: p.y + (rigMeta.is2d ? 0 : 0.25), z: p.z }, {
    scale: isElixir ? 1.35 : 1.05,
    tint: isElixir ? rgba(1.0, 0.82, 0.28) : rgba(0.3, 0.92, 0.56),
  });
  r.hitSeq++;
  hits.push({
    id: `heal-${r.hitSeq}`,
    at: { x: p.x, y: p.y + 0.9, z: p.z },
    amount: healAmount,
    kind: "heal",
  });
  if (isElixir) {
    r.elixirUsed++;
    og.assert.reachable("elixir consumed");
  } else {
    og.assert.reachable("herb consumed");
  }
  return true;
}

function moveHero2d(world: World, hero: Entity, dx: number, dy: number) {
  const p = position(world, hero);
  let nx = p.x;
  let ny = p.y;
  const shape = { shape: "box" as const, size: { x: 0.66, y: 0.8, z: 1 } };
  const identity = { x: 0, y: 0, z: 0, w: 1 };
  const filter = { mask: 1, includeSensors: false, exclude: hero };
  if (Math.abs(dx) > 0.0001) {
    const tryX = clamp(p.x + dx, -10.1, 10.1);
    const hitX = og.physics.overlap(world, { shape, position: { x: tryX, y: ny, z: 0 }, quaternion: identity, filter });
    if (!hitX.ok || hitX.value.length === 0) nx = tryX;
  }
  if (Math.abs(dy) > 0.0001) {
    const tryY = clamp(p.y + dy, -7.1, 7.1);
    const hitY = og.physics.overlap(world, { shape, position: { x: nx, y: tryY, z: 0 }, quaternion: identity, filter });
    if (!hitY.ok || hitY.value.length === 0) ny = tryY;
  }
  must(world.set(hero, og.Transform, { position: { x: nx, y: ny, z: 0 } }));
}

function finishVictory(world: World, hero: Entity, r: {
  ended: number;
  gathered: number;
  regenTicks: number;
  guardianHits: number;
  cleaves: number;
  wards: number;
  xp: number;
}) {
  r.ended = 1;
  playSfx(world, "win", { gain: 1.05 });
  og.assert.reachable("victory results");
  const hp = must(world.get(hero, og.Health));
  const score = r.gathered * 100 + r.guardianHits * 50 + (r.cleaves + r.wards) * 25 + r.xp * 2;
  finishKitRun(world, {
    won: true,
    title: "kit.rpg.victory",
    grade: hp.value >= hp.max ? "S" : "A",
    score,
    best: score,
    stats: [
      { id: "herbs", name: "kit.rpg.stat.herbs", value: r.gathered, best: true },
      { id: "heals", name: "kit.rpg.stat.heals", value: r.regenTicks, best: false },
      { id: "hits", name: "kit.rpg.stat.hits", value: r.guardianHits, best: false },
      { id: "cleaves", name: "kit.rpg.stat.cleaves", value: r.cleaves + r.wards, best: false },
      { id: "xp", name: "kit.rpg.stat.xp", value: r.xp, best: false },
    ],
  });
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

function facingQuaternion(faceX: number, faceZ: number) {
  if (rigMeta.is2d) {
    return og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, math.atan2(faceZ, faceX));
  }
  return og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-faceX, -faceZ));
}

const Play = defineSystem("KitRpg", {
  state: "session",
  value: "playing",
  after: ["og.interact", "og.inventory", "og.combat", "og.abilities"],
  reads: [
    og.Input,
    RpgUiEvent,
    og.Interacted,
    og.PickedUp,
    og.Damaged,
    og.Died,
    og.AbilityUsed,
    og.StatusTicked,
    og.Attack,
    og.Interactor,
    og.StoryEvent,
    og.AiChanged,
    og.AiActionStarted,
    og.Perception,
  ],
  writes: [
    Run,
    ShellAction,
    og.PointerLock,
    og.OrbitCamera,
    og.FirstPersonCamera,
    og.Transform,
    og.CharacterController,
    og.Container,
    og.ItemStack,
    og.Parent,
    og.Health,
    og.Hurt,
    og.Damaged,
    og.Died,
    og.AttackMove,
    og.Ability,
    og.AbilityUsed,
    og.Stat,
    og.Modifier,
    og.Status,
    og.Vfx,
    og.AiAgent,
    og.NavAgent,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null) return;
  if (r.ended) {
    rigUpdatePointerLock(world, true);
    rigSetCameraEnabled(world, hero, false);
    return;
  }

  const statAttack = world.find("kit-player/stat-attack");
  const statMaxHealth = world.find("kit-player/stat-max-health");
  const statMana = world.find("kit-player/stat-mana");
  const cleaveAbility = world.find("kit-player/ability-cleave");
  const wardAbility = world.find("kit-player/ability-ward");
  const strikeMove = world.find("kit-player/strike");

  const herb = must(og.table.row(world, "base/kit/items", "herb"));
  const elixir = must(og.table.row(world, "base/kit/items", "elixir"));
  const herbRow = must(og.table.get(world, herb, ItemRow));
  const elixirRow = must(og.table.get(world, elixir, ItemRow));
  const newHits: PushDamageNumberInput[] = [];

  for (const uiEvent of world.events(RpgUiEvent)) {
    if (uiEvent.action === "close-dialogue") {
      r.dialogueOpen = 0;
      playSfx(world, "ui", { pitch: 0.92 });
      if (r.pendingVictory > 0 && !r.ended) {
        r.pendingVictory = 0;
        finishVictory(world, hero, r);
        return;
      }
    } else if (uiEvent.action === "advance-dialogue") {
      const view = r.conversation ? og.story.view(world, r.conversation) : null;
      if (view && !view.ended && view.choices.length === 0) {
        const adv = og.story.advance(world, r.conversation);
        const after = adv.ok ? og.story.view(world, r.conversation) : null;
        if (!after || after.ended) r.dialogueOpen = 0;
      } else {
        r.dialogueOpen = 0;
      }
      playSfx(world, "ui", { pitch: 1.02 });
      if (r.dialogueOpen === 0 && r.pendingVictory > 0 && !r.ended) {
        r.pendingVictory = 0;
        finishVictory(world, hero, r);
        return;
      }
    } else if (uiEvent.action === "choose-reply") {
      const view = r.conversation ? og.story.view(world, r.conversation) : null;
      if (view && view.choices.length > 0) {
        const match = view.choices.find(
          (c) => c.id === uiEvent.value || String(c.index) === uiEvent.value,
        );
        if (match && match.enabled) {
          must(og.story.choose(world, r.conversation, match.index));
          playSfx(world, "ui", { pitch: 1.15 });
        }
      }
    } else if (uiEvent.action === "talk") {
      if (uiEvent.value === "merchant") openShop(r);
      else talkToHealer(world, r, hero, herb);
    } else if (uiEvent.action === "close-shop") {
      r.shopOpen = 0;
      playSfx(world, "ui", { pitch: 0.92 });
    } else if (uiEvent.action === "buy") {
      buy(world, r, hero, uiEvent.value);
    } else if (uiEvent.action === "stage-at") {
      // A capture's framing: the wayfarer before whoever the screen is about.
      const [x, z] = uiEvent.value.split(",").map(Number) as [number, number];
      const at = must(world.get(hero, og.Transform)).position;
      must(world.set(hero, og.Transform, { position: { x, y: at.y, z } }));
    } else if (uiEvent.action === "toggle-bag") {
      r.bagOpen = r.bagOpen ? 0 : 1;
      playSfx(world, "ui", { pitch: r.bagOpen ? 1.08 : 0.94 });
    } else if (uiEvent.action === "use-item") {
      const itemId = resolveItemId(uiEvent.value);
      const itemHandle = og.table.row(world, "base/kit/items", itemId);
      if (itemHandle.ok) {
        const rowInfo = og.table.get(world, itemHandle.value, ItemRow);
        if (rowInfo.ok) {
          if (rowInfo.value.kind === "consumable") {
            consumeItem(world, hero, itemId, itemHandle.value, rowInfo.value.healTicks, r, newHits);
          } else if (rowInfo.value.kind === "weapon") {
            const next = toggleEquipmentModifier(
              world,
              hero,
              itemId,
              "kit-player/mod-blade",
              statAttack,
              rowInfo.value.attackBonus,
              r.bladeEquipped > 0,
            );
            r.bladeEquipped = next ? 1 : 0;
          } else if (rowInfo.value.kind === "charm") {
            const next = toggleEquipmentModifier(
              world,
              hero,
              itemId,
              "kit-player/mod-charm",
              statMaxHealth,
              rowInfo.value.healthBonus,
              r.charmEquipped > 0,
            );
            r.charmEquipped = next ? 1 : 0;
          } else if (rowInfo.value.kind === "shield") {
            const next = toggleEquipmentModifier(
              world,
              hero,
              itemId,
              "kit-player/mod-buckler",
              statMaxHealth,
              rowInfo.value.healthBonus,
              r.bucklerEquipped > 0,
            );
            r.bucklerEquipped = next ? 1 : 0;
          }
        }
      }
    } else if (uiEvent.action === "cast-ability") {
      const targetAbility = uiEvent.value === "cleave" ? cleaveAbility : uiEvent.value === "ward" ? wardAbility : null;
      if (targetAbility !== null && og.abilities.ready(world, targetAbility)) {
        must(og.abilities.use(world, targetAbility));
      }
    } else if (uiEvent.action === "quick-heal") {
      if (og.inventory.count(world, hero, elixir) > 0) {
        consumeItem(world, hero, "elixir", elixir, elixirRow.healTicks, r, newHits);
      } else {
        consumeItem(world, hero, "herb", herb, herbRow.healTicks, r, newHits);
      }
    }
  }

  // Handle branching dialogue outcomes emitted by file.dialogue ("healer-gift").
  for (const ev of world.events(og.StoryEvent)) {
    if (ev.name !== "healer-gift" || r.healerGift !== 0) continue;
    const p = position(world, hero);
    if (ev.arg === "blessing") {
      r.healerGift = 1;
      const blessStatus = must(world.spawn({ name: "kit-player/status-blessing", parent: hero, bare: true }));
      must(world.insert(blessStatus, og.Status, {
        kind: "blessing",
        stacking: "refresh",
        ticks: 0,
        stacks: 1,
        maxStacks: 1,
        periodTicks: 0,
      }));
      if (statAttack !== null) {
        const mod = must(world.spawn({ parent: blessStatus, bare: true }));
        must(world.insert(mod, og.Modifier, { stat: statAttack, op: "add", amount: 1 }));
      }
      if (statMana !== null) {
        must(world.set(statMana, og.Stat, { base: MANA_MAX }));
      }
      playSfx(world, "shield", { pitch: 1.2 });
      spawnVfx(world, "burst-ring", { x: p.x, y: p.y + (rigMeta.is2d ? 0 : 0.25), z: p.z }, {
        scale: 1.4,
        tint: rgba(1.0, 0.84, 0.32),
      });
      og.assert.reachable("healer blessing chosen");
    } else if (ev.arg === "supply") {
      r.healerGift = 2;
      must(og.inventory.add(world, hero, elixir, 1));
      playSfx(world, "pickup", { pitch: 1.15 });
      spawnVfx(world, "pickup-burst", { x: p.x, y: p.y + (rigMeta.is2d ? 0 : 0.4), z: p.z }, {
        scale: 1.15,
        tint: rgba(1.0, 0.82, 0.28),
      });
      og.assert.reachable("healer supply chosen");
    }
  }

  if (actionPressed(world, "kit.bag") && !r.dialogueOpen && !r.shopOpen) {
    r.bagOpen = r.bagOpen ? 0 : 1;
    playSfx(world, "ui", { pitch: r.bagOpen ? 1.08 : 0.94 });
    og.assert.reachable("bag toggled");
  }

  // Pause 3D camera, pointer lock, player movement, and guardian aggro while UI panels are open.
  const uiOpen = r.dialogueOpen > 0 || r.bagOpen > 0 || r.shopOpen > 0;
  rigUpdatePointerLock(world, uiOpen);
  // A full-screen panel takes the input: the UI's back closes it, and
  // neither the pause key nor the moves reach the village beneath.
  const panel = r.bagOpen > 0 || r.shopOpen > 0;
  if (panel !== (og.input.actionMaps(world)[0] === "panel")) {
    og.input.setActionMaps(world, panel ? ["panel"] : ["shell", "gameplay", "panel"]);
  }
  rigSetCameraEnabled(world, hero, !uiOpen);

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

  // Movement via active spatial rig (collider-safe in 2D and CharacterController in 2.5D/3D).
  const move = uiOpen ? { x: 0, y: 0, z: 0 } : rigMoveDirection(world, hero);
  if (rigMeta.is2d) {
    moveHero2d(world, hero, move.x * MOVE_SPEED * time.scaledDt, move.y * MOVE_SPEED * time.scaledDt);
    if (Math.abs(move.x) + Math.abs(move.y) > 0.1) {
      const len = math.sqrt(move.x * move.x + move.y * move.y) || 1;
      r.faceX = move.x / len;
      r.faceZ = move.y / len;
      const blade = world.find("kit-player/blade");
      if (blade !== null) {
        must(world.set(blade, og.Transform, { position: { x: r.faceX * 0.95, y: r.faceZ * 0.95, z: 0 } }));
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
  const at = position(world, hero);
  const attack = world.get(hero, og.Attack);
  if (attack.ok && attack.value.swing > r.lastSwing) {
    r.lastSwing = attack.value.swing;
    r.swings++;
    playSfx(world, "slash", { pitch: 1.05 });
    const slashPos = rigMeta.is2d
      ? { x: at.x + r.faceX * 0.85, y: at.y + r.faceZ * 0.85, z: 0.15 }
      : { x: at.x + r.faceX * 0.85, y: at.y + 0.15, z: at.z + r.faceZ * 0.85 };
    spawnVfx(world, "slash-arc", slashPos, {
      scale: 0.95,
      quaternion: facingQuaternion(r.faceX, r.faceZ),
      tint: rgba(0.95, 0.88, 0.65),
    });
    og.ai.noise(world, { position: at, loudness: 1.4, source: hero });
    og.assert.reachable("rpg melee swung");
  }

  // Handle og.AbilityUsed events from ability-cleave and ability-ward (owner resolved from og.Parent).
  let guardian = world.find("guardian");
  for (const used of world.events(og.AbilityUsed)) {
    if (used.owner !== hero) continue;
    if (used.ability === cleaveAbility) {
      r.cleaves++;
      playSfx(world, "slash", { pitch: 0.82, gain: 1.15 });
      og.camera.shake(world, 0.24);
      const cleavePos = { x: at.x, y: at.y + (rigMeta.is2d ? 0 : 0.25), z: at.z };
      spawnVfx(world, "slash-arc", cleavePos, {
        scale: 1.65,
        quaternion: facingQuaternion(r.faceX, r.faceZ),
        tint: rgba(0.42, 0.78, 1.0),
      });
      spawnVfx(world, "burst-ring", cleavePos, {
        scale: 1.85,
        tint: rgba(0.42, 0.78, 1.0),
      });
      og.ai.noise(world, { position: at, loudness: 1.8, source: hero });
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
      playSfx(world, "shield", { pitch: 0.95, gain: 1.05 });
      spawnVfx(world, "burst-ring", { x: at.x, y: at.y + (rigMeta.is2d ? 0 : 0.25), z: at.z }, {
        scale: 1.35,
        tint: rgba(0.3, 0.95, 0.65),
      });
      og.assert.reachable("ward cast");
      const hpNow = must(world.get(hero, og.Health));
      if (hpNow.value < hpNow.max) {
        og.combat.heal(world, { target: hero, amount: 1 });
        r.hitSeq++;
        newHits.push({
          id: `ward-heal-${r.hitSeq}`,
          at: { x: at.x, y: at.y + 0.95, z: at.z },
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
    if (picked.collector !== hero) continue;
    const rowName = og.table.name(world, picked.item);
    const id = rowName.ok ? rowName.value.id : "";
    playSfx(world, "pickup", { pitch: id === "elixir" ? 1.18 : 1.0 });
    spawnVfx(world, "pickup-burst", { x: at.x, y: at.y + (rigMeta.is2d ? 0 : 0.35), z: at.z }, {
      scale: 1.0,
      tint: id === "elixir" ? rgba(1.0, 0.82, 0.28) : rgba(0.32, 0.95, 0.58),
    });
    if (id === "herb") {
      r.gathered += picked.count;
      if (r.quest === 1) og.story.progress(world, "kit-heal", "herbs", picked.count);
      og.assert.reachable("herb gathered");
    } else if (id === "elixir") {
      og.assert.reachable("elixir picked up");
    }
  }

  // Periodic heal-over-time ticks from og.Status (Silver Herb/Elixir regen or Vital Ward).
  for (const tick of world.events(og.StatusTicked)) {
    if (tick.target === hero && (tick.kind === "regen" || tick.kind === "ward")) {
      og.combat.heal(world, { target: hero, amount: 1 });
      r.regenTicks++;
      r.hitSeq++;
      const p = position(world, hero);
      newHits.push({
        id: `regen-${r.hitSeq}`,
        at: { x: p.x, y: p.y + 1.0, z: p.z },
        amount: 1,
        kind: "heal",
      });
      og.assert.reachable("regen ticked");
    }
  }

  // Combat feedback, Guardian defeat loot drop (Sun Elixir) and XP level-up Modifier.
  for (const dmg of world.events(og.Damaged)) {
    r.hitSeq++;
    const p = position(world, dmg.target);
    const sparkPos = { x: p.x, y: p.y + (rigMeta.is2d ? 0 : 0.8), z: p.z };
    if (dmg.target === guardian) {
      r.guardianHits++;
      og.time.hitStop(world, 3);
      og.camera.shake(world, 0.2);
      playSfx(world, "hit", { pitch: dmg.amount >= 3 ? 1.12 : 0.98 });
      spawnVfx(world, "hit-spark", sparkPos, { scale: 1.15, tint: rgba(1.0, 0.72, 0.3) });
    } else if (dmg.target === hero) {
      og.camera.shake(world, 0.3);
      playSfx(world, "hurt");
      spawnVfx(world, "hit-spark", sparkPos, { scale: 1.05, tint: rgba(1.0, 0.3, 0.28) });
    }
    newHits.push({
      id: `dmg-${r.hitSeq}`,
      at: { x: p.x, y: p.y + 1.05, z: p.z },
      amount: Math.round(dmg.amount),
      kind: dmg.amount >= 3 ? "crit" : "",
    });
  }
  for (const death of world.events(og.Died)) {
    if (death.entity === guardian) {
      const gPos = position(world, guardian);
      const dropPos = rigMeta.is2d
        ? { x: gPos.x, y: gPos.y, z: 0 }
        : { x: gPos.x, y: 0.2, z: gPos.z };
      must(world.despawn(death.entity));
      guardian = null;
      r.guardianDefeated = 1;
      r.guardianTelegraphTicks = 0;
      playSfx(world, "kill", { gain: 1.1 });
      spawnVfx(world, "burst-ring", { x: gPos.x, y: gPos.y + (rigMeta.is2d ? 0 : 0.5), z: gPos.z }, {
        scale: 1.9,
        tint: rgba(1.0, 0.52, 0.22),
      });
      spawnVfx(world, "pickup-burst", dropPos, {
        scale: 1.25,
        tint: rgba(1.0, 0.84, 0.26),
      });
      const elixirPrefab = og.load.prefab(world, "base/kit/elixir");
      if (elixirPrefab.ok) {
        must(world.instantiate(elixirPrefab.value, { name: "drop-elixir", position: dropPos }));
        r.elixirDropped = 1;
        og.assert.reachable("elixir dropped");
      }
      r.xp += 100;
      if (r.xp >= LEVEL_XP_GOAL && r.level < 2) {
        r.level = 2;
        if (statAttack !== null && world.find("kit-player/mod-level-atk") === null) {
          const modAtk = must(world.spawn({ name: "kit-player/mod-level-atk", parent: hero, bare: true }));
          must(world.insert(modAtk, og.Modifier, { stat: statAttack, op: "add", amount: 1 }));
        }
        if (statMaxHealth !== null && world.find("kit-player/mod-level-hp") === null) {
          const modHp = must(world.spawn({ name: "kit-player/mod-level-hp", parent: hero, bare: true }));
          must(world.insert(modHp, og.Modifier, { stat: statMaxHealth, op: "add", amount: 2 }));
        }
        playSfx(world, "upgrade", { gain: 1.1 });
        spawnVfx(world, "burst-ring", { x: at.x, y: at.y + (rigMeta.is2d ? 0 : 0.3), z: at.z }, {
          scale: 1.6,
          tint: rgba(1.0, 0.86, 0.3),
        });
        r.hitSeq++;
        newHits.push({
          id: `xp-${r.hitSeq}`,
          at: { x: at.x, y: at.y + 1.25, z: at.z },
          amount: 100,
          color: "#f5c542",
          kind: "crit",
        });
        og.assert.reachable("hero leveled up");
      }
      og.assert.reachable("guardian defeated");
    }
  }

  // Guardian Boss AI (og.AiAgent + file.behaviour + og.Perception + og.NavAgent):
  // Pauses cleanly whenever dialogue or satchel is open.
  const overheadBars: OverheadBar[] = [];
  if (guardian !== null) {
    must(world.set(guardian, og.AiAgent, { active: !uiOpen }));
    must(world.set(guardian, og.NavAgent, { drive: !uiOpen }));
    const gPos = position(world, guardian);
    if (!uiOpen) {
      const perc = world.get(guardian, og.Perception);
      if (perc.ok && ((perc.value.sees && perc.value.target === hero) || perc.value.heard)) {
        r.aiDetections++;
        og.assert.reachable("guardian perceived player");
      }
      const nav = world.get(guardian, og.NavAgent);
      if (nav.ok && nav.value.plans > r.aiNavPlans) {
        r.aiNavPlans = nav.value.plans;
        og.assert.reachable("guardian patrolled");
      }

      const desc = og.ai.describe(world, guardian);
      if (desc?.state === "telegraph") {
        if (r.guardianTelegraphTicks === 0) {
          r.guardianTelegraphs++;
          playSfx(world, "accent", { pitch: 0.65, gain: 0.72 });
          spawnVfx(world, "burst-ring", { x: gPos.x, y: gPos.y + (rigMeta.is2d ? 0 : 0.3), z: gPos.z }, {
            scale: 1.45,
            tint: rgba(1.0, 0.36, 0.18),
          });
          og.assert.reachable("guardian telegraphed");
        }
        r.guardianTelegraphTicks = Math.min(GUARDIAN_TELEGRAPH_TICKS, r.guardianTelegraphTicks + 1);
        const pulse = 1 + 0.14 * (r.guardianTelegraphTicks / GUARDIAN_TELEGRAPH_TICKS);
        if (!rigMeta.is2d) {
          const dx = at.x - gPos.x;
          const dz = at.z - gPos.z;
          must(world.set(guardian, og.Transform, {
            scale: { x: pulse, y: pulse, z: pulse },
            quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(dx, dz)),
          }));
        } else {
          must(world.set(guardian, og.Transform, { scale: { x: pulse, y: pulse, z: 1 } }));
        }
      } else if (r.guardianTelegraphTicks > 0) {
        r.guardianTelegraphTicks = 0;
        must(world.set(guardian, og.Transform, { scale: { x: 1, y: 1, z: 1 } }));
      }
    }

    for (const action of world.events(og.AiActionStarted)) {
      if (action.entity !== guardian || action.name !== "strike") continue;
      if (!uiOpen) {
        r.guardianStrikes++;
        playSfx(world, "slash", { pitch: 0.64, gain: 1.12 });
        spawnVfx(world, "burst-ring", { x: gPos.x, y: gPos.y + (rigMeta.is2d ? 0 : 0.35), z: gPos.z }, {
          scale: 1.75,
          tint: rgba(1.0, 0.25, 0.15),
        });
        const dx = at.x - gPos.x;
        const dy = rigMeta.is2d ? at.y - gPos.y : at.z - gPos.z;
        if (math.sqrt(dx * dx + dy * dy) <= GUARDIAN_STRIKE_RANGE) {
          og.combat.damage(world, { target: hero, amount: 1, source: guardian });
        }
        og.assert.reachable("guardian struck");
      }
      og.ai.finish(world, guardian, true, "strike");
    }

    const gHp = world.get(guardian, og.Health);
    if (gHp.ok && !gHp.value.dead) {
      overheadBars.push({
        id: "guardian",
        entity: guardian as number,
        at: formatWorldPoint(gPos),
        value: Math.max(0, Math.round(gHp.value.value)),
        max: Math.max(1, Math.round(gHp.value.max)),
        side: "enemy",
        resource: r.guardianTelegraphTicks > 0 ? r.guardianTelegraphTicks / GUARDIAN_TELEGRAPH_TICKS : 0,
        resourceMax: r.guardianTelegraphTicks > 0 ? 1 : 0,
      });
    }
  }

  // Healer interaction drives quest acceptance (with branching choice), reminders, and clean victory dialogue.
  const healer = world.find("healer");
  const merchant = world.find("merchant");
  for (const event of world.events(og.Interacted)) {
    if (event.interactor !== hero) continue;
    if (event.target === healer) talkToHealer(world, r, hero, herb);
    else if (event.target === merchant) openShop(r);
  }

  if (actionPressed(world, "kit.heal") && !uiOpen) {
    if (og.inventory.count(world, hero, elixir) > 0) {
      consumeItem(world, hero, "elixir", elixir, elixirRow.healTicks, r, newHits);
    } else {
      consumeItem(world, hero, "herb", herb, herbRow.healTicks, r, newHits);
    }
  }

  r.herbs = og.inventory.count(world, hero, herb);
  r.elixirs = og.inventory.count(world, hero, elixir);
  const hpComp = must(world.get(hero, og.Health));
  const health = Math.max(0, Math.round(hpComp.value));
  const healthMax = Math.max(1, Math.round(hpComp.max || maxHpVal));
  const manaNow = Math.max(0, Math.min(MANA_MAX, Math.round(statValue(world, statMana, MANA_MAX))));
  r.mana = manaNow;

  if (health <= 0 && !r.ended) {
    r.ended = 2;
    r.dialogueOpen = 0;
    r.bagOpen = 0;
    playSfx(world, "lose", { gain: 1.05 });
    if (r.quest === 1) must(og.story.failQuest(world, "kit-heal"));
    finishKitRun(world, {
      won: false,
      title: "kit.rpg.defeat",
      grade: "",
      score: r.gathered * 100 + r.xp,
      best: r.gathered * 100 + r.xp,
      stats: [
        { id: "herbs", name: "kit.rpg.stat.herbs", value: r.gathered, best: false },
        { id: "xp", name: "kit.rpg.stat.xp", value: r.xp, best: false },
      ],
    });
  }

  // Collect active StatusGrid buffs on the hero from ECS og.Status children.
  const buffs: RpgBuffState[] = [];
  for (const child of world.children(hero)) {
    const statusRes = world.get(child, og.Status);
    if (!statusRes.ok) continue;
    const status = statusRes.value;
    if (status.kind === "regen") {
      const rem = status.ticks / 60;
      buffs.push({
        id: "regen",
        icon: "leaf",
        nameKey: "kit.rpg.status.regen",
        stacks: status.stacks,
        remaining: rem,
        duration: 4,
        expiring: rem > 0 && rem <= 1.5,
      });
    } else if (status.kind === "ward") {
      const rem = status.ticks / 60;
      buffs.push({
        id: "ward",
        icon: "shield",
        nameKey: "kit.rpg.status.ward",
        stacks: status.stacks,
        remaining: rem,
        duration: 3,
        expiring: rem > 0 && rem <= 1.2,
      });
    } else if (status.kind === "blessing") {
      buffs.push({
        id: "blessing",
        icon: "star",
        nameKey: "kit.rpg.status.blessing",
        stacks: 1,
        remaining: 0,
        duration: 0,
        expiring: false,
      });
    }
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
    const equipped = (id === "blade" && r.bladeEquipped > 0) || (id === "charm" && r.charmEquipped > 0) || (id === "buckler" && r.bucklerEquipped > 0);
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
      row: id,
      kind: rowInfo.value.kind,
      attackBonus: rowInfo.value.attackBonus,
      healthBonus: rowInfo.value.healthBonus,
      healTicks: rowInfo.value.healTicks,
    });
  }

  const cleaveComp = cleaveAbility !== null ? world.get(cleaveAbility, og.Ability) : null;
  const wardComp = wardAbility !== null ? world.get(wardAbility, og.Ability) : null;
  const cleaveUi = abilityCooldownView(cleaveComp?.ok ? cleaveComp.value : null, manaNow);
  const wardUi = abilityCooldownView(wardComp?.ok ? wardComp.value : null, manaNow);
  const healCount = r.elixirs + r.herbs;
  const healReady = healCount > 0 && health < healthMax;

  const interactor = world.get(hero, og.Interactor);
  const focus = interactor.ok ? interactor.value.focus : 0;
  const view = r.conversation ? og.story.view(world, r.conversation) : null;
  const line = view?.text ?? "";
  const replies: RpgConversationReply[] = view
    ? view.choices.filter((c) => c.enabled).map((c, idx) => ({
        id: c.id,
        number: idx + 1,
        text: c.text,
        used: c.visited,
      }))
    : [];

  const questSteps = r.quest === 0
    ? [{ id: "talk", textKey: "kit.rpg.quest.talk", done: false, tag: "" }]
    : [
        { id: "forage", textKey: "kit.rpg.quest.forage", done: r.herbs >= HERB_GOAL || r.quest === 2, tag: `${Math.min(r.herbs, HERB_GOAL)} / ${HERB_GOAL}` },
        { id: "deliver", textKey: "kit.rpg.quest.deliver", done: r.quest === 2, tag: "" },
      ];

  must(rpgHud(world).update((prev) => {
    let nextHits = stepDamageNumbers(prev.hits);
    for (const h of newHits) {
      nextHits = pushDamageNumber(nextHits, h, { max: 10, tick: time.tick });
    }
    return {
      vitals: { name: "Wayfarer", portrait: 0, level: r.level, health, healthMax, mana: manaNow, manaMax: MANA_MAX, plate: "large", down: health === 0 },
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
          count: healCount,
          ready: healReady,
          unaffordable: !healReady,
          reasonKey: healCount === 0 ? "kit.rpg.reason.noHerbs" : health >= healthMax ? "kit.rpg.reason.fullHp" : "",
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
      healTouch: {
        left: 0,
        total: 0,
        charges: healCount,
        max: healCount > 1 ? Math.max(healCount, 4) : 0,
        disabled: !healReady,
      },
      buffs,
      overheadBars,
      questNameKey: "kit.rpg.quest.title",
      questSteps,
      conversation: {
        open: r.dialogueOpen > 0 && line !== "",
        speakerKey: "kit.rpg.healer.name",
        line,
        replies,
        selected: replies[0]?.id ?? "",
      },
      prompt: {
        visible: focus !== 0 && (focus === healer || focus === merchant),
        entity: focus as number,
        verbKey: focus === merchant ? "village.trade" : "kit.rpg.prompt.talk",
        nameKey: focus === merchant ? "village.merchant" : "kit.rpg.healer.name",
      },
      bagOpen: r.bagOpen > 0,
      bagItems,
      shopOpen: r.shopOpen > 0,
      gold: r.gold,
      stock: stockView(world),
      bought: { row: OFFERS[r.boughtRow]?.row ?? "", seq: r.boughtSeq },
      attack: r.attack,
      maxHealth: r.maxHealth,
      compass: compassView(world, hero),
      hits: nextHits,
    };
  }));
});

/** Sable's stock, by row. */
function stockView(world: World) {
  const merchant = world.find("merchant");
  const out: Record<string, { count: number; nameKey: string; icon: string; rarity: string }> = {};
  for (const o of OFFERS) {
    const row = must(og.table.row(world, "base/kit/items", o.row));
    const info = must(og.table.get(world, row, ItemRow));
    out[o.row] = { count: merchant !== null ? og.inventory.count(world, merchant, row) : 0, nameKey: info.nameKey, icon: info.icon, rarity: info.rarity };
  }
  return out;
}

/** The compass: where the camera looks and where the healer, Sable and the guardian stand. */
function compassView(world: World, hero: Entity) {
  const turn = (a: number) => ((a % (2 * Math.PI)) + 2 * Math.PI) % (2 * Math.PI);
  const orbit = world.get(hero, og.OrbitCamera);
  const at = position(world, hero);
  const marks = [
    ["healer", "objective", "star"],
    ["merchant", "poi", "coin"],
    ["guardian", "enemy", ""],
  ] as const;
  const pois = [];
  for (const [name, kind, icon] of marks) {
    const e = world.find(name);
    if (e === null) continue;
    const p = position(world, e);
    const dx = p.x - at.x, dz = p.z - at.z;
    pois.push({ id: name, bearing: turn(math.atan2(dx, -dz)), distance: Math.round(math.sqrt(dx * dx + dz * dz)), kind, icon });
  }
  return { heading: turn(-(orbit.ok ? orbit.value.azimuth : 0)), pois };
}

/** The healer's conversation: the quest's request, its reminder, or its thanks. */
function talkToHealer(world: World, r: Value<typeof Run>, hero: Entity, herb: Parameters<typeof og.inventory.count>[2]) {
  r.shopOpen = 0;
  playSfx(world, "ui", { pitch: 1.06 });
  if (!r.quest) {
    must(og.story.startQuest(world, "kit-heal"));
    const existing = og.inventory.count(world, hero, herb);
    if (existing > 0) og.story.progress(world, "kit-heal", "herbs", existing);
    r.quest = 1;
    r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "request" }));
    r.dialogueOpen = 1;
    r.bagOpen = 0;
    og.assert.reachable("quest accepted");
  } else if (r.quest === 1 && og.inventory.count(world, hero, herb) >= HERB_GOAL) {
    must(og.inventory.remove(world, hero, herb, HERB_GOAL));
    og.story.progress(world, "kit-heal", "deliver", 1);
    r.quest = 2;
    r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "thanks" }));
    r.dialogueOpen = 1;
    r.bagOpen = 0;
    r.pendingVictory = 1;
    playSfx(world, "beacon", { pitch: 1.1 });
    og.assert.reachable("quest completed");
  } else if (r.quest === 1) {
    r.conversation = must(og.story.start(world, { dialogue: "kit-healer", node: "remind" }));
    r.dialogueOpen = 1;
    r.bagOpen = 0;
  }
}

/** Sable's stall opens; the bag and any conversation close. */
function openShop(r: Value<typeof Run>) {
  r.shopOpen = 1;
  r.bagOpen = 0;
  r.dialogueOpen = 0;
}

/** One of `row` from Sable's stock into the wayfarer's satchel, for its price. */
function buy(world: World, r: Value<typeof Run>, hero: Entity, row: string) {
  const offer = OFFERS.find((o) => o.row === row);
  const merchant = world.find("merchant");
  const item = og.table.row(world, "base/kit/items", row);
  if (!offer || merchant === null || !item.ok) return;
  if (r.gold < offer.price || og.inventory.count(world, merchant, item.value) === 0) {
    playSfx(world, "ui", { pitch: 0.7 });
    return;
  }
  if (!og.inventory.add(world, hero, item.value, 1).ok) return;
  must(og.inventory.remove(world, merchant, item.value, 1));
  r.gold -= offer.price;
  r.boughtSeq += 1;
  r.boughtRow = OFFERS.indexOf(offer);
  playSfx(world, "pickup", { pitch: 1.1 });
  og.assert.reachable("bought from the stall");
}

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
      // The satchel key lives in the panel map: it still closes the satchel while a panel holds the input.
      { name: "kit.bag", label: "Satchel", actionMap: "panel", bindings: [{ control: "KeyI" }, { control: "Tab" }, { control: "pad.back" }] },
    ]);
    rpgHud(world);
    must(og.table.load(world, "base/kit/items", ItemRow));
    must(og.story.load(world, "base/kit/quest"));
    must(og.story.load(world, "base/kit/dialogue"));
    must(og.load.prefab(world, "base/kit/elixir"));

    const hero = world.find("kit-player")!;
    // Populate starter gear in satchel: Iron Blade starts equipped (via prefab mod-blade); Vitality Charm starts unequipped.
    const blade = must(og.table.row(world, "base/kit/items", "blade"));
    const charm = must(og.table.row(world, "base/kit/items", "charm"));
    must(og.inventory.add(world, hero, blade, 1));
    must(og.inventory.add(world, hero, charm, 1));
    // The wayfarer's purse and pack, and Sable's stock.
    must(world.resource(Run)).gold = STARTING_GOLD;
    must(og.inventory.add(world, hero, must(og.table.row(world, "base/kit/items", "bread")), 3));
    must(og.inventory.add(world, hero, must(og.table.row(world, "base/kit/items", "lantern")), 1));
    must(og.inventory.add(world, hero, must(og.table.row(world, "base/kit/items", "ember")), 1));
    const merchant = world.find("merchant")!;
    for (const offer of OFFERS) must(og.inventory.add(world, merchant, must(og.table.row(world, "base/kit/items", offer.row)), offer.stock));

    attachRigCamera(world, hero, {
      height: 14,
      distance: 7.2,
      polar: 1.15,
      shoulderX: 0,
      shoulderY: 0.25,
      offset: { x: 0, y: 13.5, z: 11.5 },
      lookOffset: { x: 0, y: 0.6, z: 0 },
    });

    if (rigMeta.is2d) {
      const nav2d = build2dGardenGrid(world);
      const g = world.find("guardian");
      if (g !== null) must(world.set(g, og.NavAgent, { nav: nav2d }));
    }
  },
  commands: {
    rpg_close_dialogue: (world: World) => sendRpgUi(world, "close-dialogue"),
    rpg_advance_dialogue: (world: World) => sendRpgUi(world, "advance-dialogue"),
    rpg_reply: (world: World, args: readonly string[]) => sendRpgUi(world, "choose-reply", args[0] ?? "0"),
    rpg_equip: (world: World, args: readonly string[]) => sendRpgUi(world, "use-item", args[0] ?? ""),
    rpg_cast: (world: World, args: readonly string[]) => sendRpgUi(world, "cast-ability", args[0] ?? ""),
    rpg_heal: (world: World) => sendRpgUi(world, "quick-heal"),
    // A capture's panel opened before the tick (an intent sent then is read
    // before play starts): bag, shop or dialogue.
    rpg_open: (world: World, args: readonly string[]) => {
      const r = must(world.resource(Run));
      const hero = world.find("kit-player")!;
      if (args[0] === "bag") r.bagOpen = 1;
      else if (args[0] === "shop") openShop(r);
      else if (args[0] === "dialogue") talkToHealer(world, r, hero, must(og.table.row(world, "base/kit/items", "herb")));
    },
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;
    const cleaveEntity = world.find("kit-player/ability-cleave");
    const cleave = cleaveEntity !== null ? world.get(cleaveEntity, og.Ability) : null;
    const g = world.find("guardian");
    const gAi = g !== null ? world.get(g, og.AiAgent) : null;
    return {
      quest: r.quest,
      herbs: r.herbs,
      elixirs: r.elixirs,
      swings: r.swings,
      cleaves: r.cleaves,
      wards: r.wards,
      cleaveCharges: cleave?.ok ? cleave.value.charges : 0,
      attack: r.attack,
      maxHealth: r.maxHealth,
      mana: r.mana,
      bladeEquipped: r.bladeEquipped,
      charmEquipped: r.charmEquipped,
      healerGift: r.healerGift,
      aiNavPlans: r.aiNavPlans,
      aiDetections: r.aiDetections,
      guardianActive: gAi?.ok ? (gAi.value.active ? 1 : 0) : 0,
      guardianHits: r.guardianHits,
      guardianDefeated: r.guardianDefeated,
      elixirDropped: r.elixirDropped,
      elixirUsed: r.elixirUsed,
      xp: r.xp,
      level: r.level,
      regenTicks: r.regenTicks,
      dialogueOpen: r.dialogueOpen,
      pendingVictory: r.pendingVictory,
      bagOpen: r.bagOpen,
      shopOpen: r.shopOpen,
      gold: r.gold,
      health: Math.round(must(world.get(hero, og.Health)).value),
      ended: r.ended,
    };
  },
};
