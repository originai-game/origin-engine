import {
  og,
  math,
  defineEvent,
  defineResource,
  defineSystem,
  f32,
  list,
  str,
  u32,
  type Entity,
  type Vector3,
  type World,
} from "@origingame/engine";
import {
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  pushDamageNumber,
  saveBestScore,
  spawnVfx,
  stepDamageNumbers,
  type FloatingNumber,
} from "./kit-support.ts";
import { KitFraming } from "./kit-framing.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { CardRow } from "./schema/cards.ts";
import {
  cardHits,
  cardHud,
  type CampfireOfferView,
  type CardRewardOfferView,
  type CardSlotView,
  type EnemySlotView,
  type PileEntryView,
  type StatusBadgeView,
} from "./hud-state.ts";

export { CardRow } from "./schema/cards.ts";

const CARDS_TABLE = "base/kit/tables/cards";
const BEST_SCORE_KEY = "kit.card.best";
const IS_2D = kitForm === "2d";
const BASE_ENERGY = 3;
const DRAW_PER_TURN = 5;
const MAX_HAND = 7;
const NONE_SLOT = 99;
const CAMPFIRE_HEAL = 10;

// Deterministic 60Hz tick-counted beat pauses (~0.43s) so enemy lunges, popups & defeats read clearly.
const BEAT_PAUSE_TICKS = 26;
const BEAT_IDLE = 0;
const BEAT_ENEMY_1 = 2;
const BEAT_NEXT_TURN = 3;
const BEAT_VICTORY = 4;
const BEAT_DEFEAT = 5;

const PHASE_COMBAT = 0;
const PHASE_REWARD = 1;
const PHASE_ENDED = 2;
const PHASE_CAMPFIRE = 3;

const RELIC_NONE = 0;
const RELIC_LANTERN = 1; // +1 Max Energy via og.Modifier
const RELIC_EMBLEM = 2; // +2 Strength via og.Modifier

const ALL_ENEMY_ENTITIES = ["enemy-0", "enemy-1", "enemy-2"] as const;

type IntentKind = "attack" | "defend" | "venom" | "buff" | "hex";

interface EnemyIntentSpec {
  readonly kind: IntentKind;
  readonly value: number;
  readonly statusStacks?: number;
}

interface EnemySlotSpec {
  readonly entityName: string;
  readonly nameKey: string;
  readonly maxHp: number;
  readonly intents: readonly EnemyIntentSpec[];
}

interface EncounterSpec {
  readonly enemies: readonly EnemySlotSpec[];
}

const ENCOUNTERS: readonly EncounterSpec[] = [
  {
    enemies: [
      {
        entityName: "enemy-0",
        nameKey: "kit.card.enemy.sentinel",
        maxHp: 24,
        intents: [
          { kind: "attack", value: 6 },
          { kind: "defend", value: 6 },
          { kind: "attack", value: 9 },
        ],
      },
    ],
  },
  {
    // Multi-enemy encounter: front Marauder + back Hex Alchemist with distinct intents.
    enemies: [
      {
        entityName: "enemy-0",
        nameKey: "kit.card.enemy.marauder",
        maxHp: 18,
        intents: [
          { kind: "attack", value: 5 },
          { kind: "defend", value: 5 },
          { kind: "attack", value: 8 },
        ],
      },
      {
        entityName: "enemy-1",
        nameKey: "kit.card.enemy.alchemist",
        maxHp: 16,
        intents: [
          { kind: "venom", value: 4, statusStacks: 2 },
          { kind: "hex", value: 5, statusStacks: 1 },
          { kind: "attack", value: 7 },
        ],
      },
    ],
  },
  {
    enemies: [
      {
        entityName: "enemy-2",
        nameKey: "kit.card.enemy.warden",
        maxHp: 38,
        intents: [
          { kind: "attack", value: 9 },
          { kind: "buff", value: 8, statusStacks: 1 },
          { kind: "attack", value: 13 },
        ],
      },
    ],
  },
];

const CAMPFIRE_OFFERS: readonly CampfireOfferView[] = [
  {
    id: "camp-rest",
    offerIndex: 0,
    keyHint: "1",
    nameKey: "kit.card.campfire.rest.name",
    textKey: "kit.card.campfire.rest.text",
    typeKey: "kit.card.type.rest",
    icon: "heart",
    rarity: "uncommon",
  },
  {
    id: "camp-lantern",
    offerIndex: 1,
    keyHint: "2",
    nameKey: "kit.card.relic.lantern.name",
    textKey: "kit.card.relic.lantern.text",
    typeKey: "kit.card.type.relic",
    icon: "bolt",
    rarity: "rare",
  },
  {
    id: "camp-emblem",
    offerIndex: 2,
    keyHint: "3",
    nameKey: "kit.card.relic.emblem.name",
    textKey: "kit.card.relic.emblem.text",
    typeKey: "kit.card.type.relic",
    icon: "fire",
    rarity: "rare",
  },
];

const HERO_BASE: Vector3 = IS_2D ? { x: -2.6, y: 0.85, z: 0 } : { x: -2.35, y: 0.4, z: 0 };
const ENEMY_SINGLE_BASE: Vector3 = IS_2D ? { x: 2.6, y: 0.85, z: 0 } : { x: 2.35, y: 0.4, z: 0 };
const ENEMY_DUO_BASES: readonly [Vector3, Vector3] = IS_2D
  ? [
      { x: 1.85, y: 0.95, z: 0 },
      { x: 3.55, y: 0.72, z: 0.1 },
    ]
  : [
      { x: 1.85, y: 0.4, z: 0.75 },
      { x: 3.15, y: 0.4, z: -0.75 },
    ];
const PARKED_POS: Vector3 = IS_2D ? { x: 0, y: -80, z: 0 } : { x: 0, y: -30, z: -100 };

const CardUiEvent = defineEvent("CardUiEvent", {
  action: str(24),
  index: u32(0),
});

export function sendCardUi(world: World, action: string, index = 0) {
  must(og.input.intent(world, CardUiEvent, { action, index }));
}

const Run = defineResource("CardRun", {
  encounter: u32(0),
  turn: u32(1),
  phase: u32(PHASE_COMBAT),
  beatKind: u32(BEAT_IDLE),
  beatTicks: u32(0),
  energy: u32(BASE_ENERGY),
  maxEnergy: u32(BASE_ENERGY),
  heroBlock: u32(0),
  enemyBlock0: u32(0),
  enemyBlock1: u32(0),
  targetEnemy: u32(0),
  intentStep: u32(0),
  selectedSlot: u32(NONE_SLOT),
  openPile: u32(0), // 0 = closed, 1 = draw, 2 = discard, 3 = exhaust
  relicKind: u32(RELIC_NONE),
  campfiresDone: u32(0),
  cardsPlayed: u32(0),
  totalTurns: u32(1),
  statusTicks: u32(0),
  rewardsDrafted: u32(0),
  exhaustedTotal: u32(0),
  aoePlays: u32(0),
  heroLunge: f32(0),
  enemyLunge0: f32(0),
  enemyLunge1: f32(0),
  ended: u32(0), // 0 = running, 1 = victory, 2 = defeat
  hitSeq: u32(0),
  tick: u32(0),
  hudSyncTicks: u32(2),
  deck: list(u32(), 32),
  drawPile: list(u32(), 32),
  hand: list(u32(), 8),
  discardPile: list(u32(), 32),
  exhaustPile: list(u32(), 32),
  rewardOffers: list(u32(), 3),
});

interface RunState {
  encounter: number;
  turn: number;
  phase: number;
  beatKind: number;
  beatTicks: number;
  energy: number;
  maxEnergy: number;
  heroBlock: number;
  enemyBlock0: number;
  enemyBlock1: number;
  targetEnemy: number;
  intentStep: number;
  selectedSlot: number;
  openPile: number;
  relicKind: number;
  campfiresDone: number;
  cardsPlayed: number;
  totalTurns: number;
  statusTicks: number;
  rewardsDrafted: number;
  exhaustedTotal: number;
  aoePlays: number;
  heroLunge: number;
  enemyLunge0: number;
  enemyLunge1: number;
  ended: number;
  hitSeq: number;
  tick: number;
  hudSyncTicks: number;
  deck: readonly number[];
  drawPile: readonly number[];
  hand: readonly number[];
  discardPile: readonly number[];
  exhaustPile: readonly number[];
  rewardOffers: readonly number[];
}

interface CardData {
  readonly rowIndex: number;
  readonly id: string;
  readonly nameKey: string;
  readonly textKey: string;
  readonly icon: string;
  readonly cardType: string;
  readonly rarity: string;
  readonly cost: number;
  readonly damage: number;
  readonly block: number;
  readonly heal: number;
  readonly draw: number;
  readonly energyGain: number;
  readonly statusKind: string;
  readonly statusStacks: number;
  readonly aoe: number;
  readonly exhaust: number;
  readonly starterCount: number;
  readonly rewardPool: number;
}

interface BestScoreCache {
  readonly best: number;
  readonly req: number;
  readonly loaded: boolean;
}

function getCardCatalog(world: World): readonly CardData[] {
  const scope = og.ui.scope(world, "card-catalog");
  const cache = scope.writable<readonly CardData[] | null>("rows", null);
  const existing = scope.get(cache);
  if (existing !== null && existing.length > 0) return existing;
  const rows = must(og.table.rows(world, CARDS_TABLE));
  const loaded: CardData[] = rows.map((row, rowIndex) => {
    const info = must(og.table.get(world, row, CardRow));
    const rowName = must(og.table.name(world, row));
    return {
      rowIndex,
      id: rowName.id,
      nameKey: info.nameKey,
      textKey: info.textKey,
      icon: info.icon,
      cardType: info.cardType,
      rarity: info.rarity,
      cost: info.cost,
      damage: info.damage,
      block: info.block,
      heal: info.heal,
      draw: info.draw,
      energyGain: info.energyGain,
      statusKind: info.statusKind,
      statusStacks: info.statusStacks,
      aoe: info.aoe,
      exhaust: info.exhaust,
      starterCount: info.starterCount,
      rewardPool: info.rewardPool,
    };
  });
  cache.set(loaded);
  return loaded;
}

function bestScoreStore(world: World) {
  const scope = og.ui.scope(world, "card-best");
  return {
    scope,
    cache: scope.writable<BestScoreCache>("cache", { best: 0, req: 0, loaded: false }),
  };
}

function syncBestScore(world: World): number {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  if (cur.loaded) return cur.best;
  if (cur.req === 0) {
    const req = loadBestScore(world, BEST_SCORE_KEY);
    cache.set({ best: cur.best, req, loaded: req === 0 });
    return cur.best;
  }
  const polled = pollBestScore(world, cur.req, cur.best);
  if (polled.done) {
    cache.set({ best: polled.best, req: 0, loaded: true });
    return polled.best;
  }
  return cur.best;
}

function recordBestScore(world: World, score: number): { best: number; isNewBest: boolean } {
  const { scope, cache } = bestScoreStore(world);
  const cur = scope.get(cache);
  const saved = saveBestScore(world, score, cur.best, BEST_SCORE_KEY);
  cache.set({ best: saved.best, req: cur.req, loaded: cur.loaded });
  return { best: saved.best, isNewBest: saved.isNewBest };
}

function readStat(world: World, name: string, fallback: number): number {
  const ent = world.find(name);
  if (ent === null) return fallback;
  const s = world.get(ent, og.Stat);
  if (!s.ok) return fallback;
  // Before the first abilities tick, value may be 0 while base is > 0.
  if (s.value.value === 0 && s.value.base > 0) return s.value.base;
  return s.value.value;
}

function addStatModifier(world: World, hero: Entity, statName: string, amount: number) {
  const statEnt = world.find(statName);
  if (statEnt === null || amount === 0) return;
  const mod = must(world.spawn({ parent: hero, bare: true }));
  must(world.insert(mod, og.Modifier, { stat: statEnt, op: "add", amount }));
}

function activeEncounterSpec(encounter: number): EncounterSpec {
  return ENCOUNTERS[Math.min(encounter, ENCOUNTERS.length - 1)]!;
}

function enemyBasePos(encounter: number, slotIndex: number): Vector3 {
  const spec = activeEncounterSpec(encounter);
  if (spec.enemies.length <= 1) return ENEMY_SINGLE_BASE;
  return ENEMY_DUO_BASES[slotIndex === 0 ? 0 : 1];
}

function enemyEntityAt(world: World, encounter: number, slotIndex: number): Entity | null {
  const spec = activeEncounterSpec(encounter).enemies[slotIndex];
  if (!spec) return null;
  return world.find(spec.entityName);
}

function isEnemyAlive(world: World, encounter: number, slotIndex: number): boolean {
  const ent = enemyEntityAt(world, encounter, slotIndex);
  if (ent === null) return false;
  const hp = world.get(ent, og.Health);
  return hp.ok && !hp.value.dead && hp.value.value > 0;
}

function livingEnemySlots(world: World, encounter: number): number[] {
  const spec = activeEncounterSpec(encounter);
  const out: number[] = [];
  for (let i = 0; i < spec.enemies.length; i++) {
    if (isEnemyAlive(world, encounter, i)) out.push(i);
  }
  return out;
}

function ensureValidTarget(world: World, r: RunState): number {
  if (isEnemyAlive(world, r.encounter, r.targetEnemy)) return r.targetEnemy;
  const living = livingEnemySlots(world, r.encounter);
  r.targetEnemy = living.length > 0 ? living[0]! : 0;
  return r.targetEnemy;
}

function getEnemyBlock(r: RunState, slot: number): number {
  return slot === 0 ? r.enemyBlock0 : r.enemyBlock1;
}

function setEnemyBlock(r: RunState, slot: number, value: number) {
  if (slot === 0) r.enemyBlock0 = value;
  else r.enemyBlock1 = value;
}

function setEnemyLunge(r: RunState, slot: number, value: number) {
  if (slot === 0) r.enemyLunge0 = value;
  else r.enemyLunge1 = value;
}

function shuffleNumbers(world: World, items: readonly number[]): number[] {
  if (items.length <= 1) return [...items];
  const rng = must(world.resource(og.Rng));
  const perm = rng.permutation(items.length);
  return perm.map((idx) => items[idx]!);
}

function drawCards(world: World, r: RunState, count: number) {
  const hand = [...r.hand];
  let drawPile = [...r.drawPile];
  let discardPile = [...r.discardPile];
  for (let i = 0; i < count; i++) {
    if (hand.length >= MAX_HAND) break;
    if (drawPile.length === 0) {
      if (discardPile.length === 0) break;
      drawPile = shuffleNumbers(world, discardPile);
      discardPile = [];
      og.assert.reachable("deck reshuffled");
    }
    const next = drawPile.pop();
    if (next !== undefined) hand.push(next);
  }
  r.hand = hand;
  r.drawPile = drawPile;
  r.discardPile = discardPile;
}

function statusStacks(world: World, target: Entity, kind: string): number {
  const entities = world.resource(og.AbilityEntities);
  if (!entities.ok) return 0;
  let total = 0;
  for (const s of entities.value.statuses) {
    if (!world.alive(s)) continue;
    const p = world.get(s, og.Parent);
    const st = world.get(s, og.Status);
    if (p.ok && p.value.entity === target && st.ok && st.value.kind === kind) {
      total += st.value.stacks;
    }
  }
  return total;
}

function clearStatuses(world: World, target: Entity) {
  const entities = world.resource(og.AbilityEntities);
  if (!entities.ok) return;
  for (const s of entities.value.statuses) {
    if (!world.alive(s)) continue;
    const p = world.get(s, og.Parent);
    if (p.ok && p.value.entity === target) {
      must(world.despawn(s));
    }
  }
}

function decrementStatus(world: World, target: Entity, kind: string, amount = 1) {
  const entities = world.resource(og.AbilityEntities);
  if (!entities.ok) return;
  let left = amount;
  for (const s of entities.value.statuses) {
    if (left <= 0 || !world.alive(s)) continue;
    const p = world.get(s, og.Parent);
    const st = world.get(s, og.Status);
    if (p.ok && p.value.entity === target && st.ok && st.value.kind === kind) {
      const take = Math.min(st.value.stacks, left);
      const next = st.value.stacks - take;
      left -= take;
      if (next <= 0) must(world.despawn(s));
      else must(world.set(s, og.Status, { stacks: next }));
    }
  }
}

/**
 * Apply a turn-based og.Status (ticks: 0, periodTicks: 0).
 * Poison and Weak NEVER tick on wall-clock timers — they resolve strictly at turn boundaries.
 */
function applyStatus(world: World, target: Entity, kind: string, stacks: number) {
  if (stacks <= 0) return;
  const status = must(world.spawn({ parent: target, bare: true }));
  must(
    world.insert(status, og.Status, {
      kind,
      stacking: "stack",
      ticks: 0,
      stacks,
      maxStacks: 20,
      periodTicks: 0,
    }),
  );
  og.assert.reachable(`status ${kind} applied`);
}

function flashEntity(world: World, entity: Entity, color: { r: number; g: number; b: number }) {
  og.tween.flash(world, { entity, color, amount: 0.9, duration: 0.16 });
}

function vfxPoint(pos: Vector3): Vector3 {
  return IS_2D
    ? { x: pos.x, y: pos.y + 0.15, z: pos.z + 0.4 }
    : { x: pos.x, y: pos.y + 0.85, z: pos.z };
}

function addFloatingHit(
  r: RunState,
  pending: FloatingNumber[],
  pos: Vector3,
  amount: number,
  opts?: { kind?: string; color?: string },
) {
  if (amount <= 0) return;
  r.hitSeq++;
  const yOffset = IS_2D ? 0.95 : 1.55;
  const next = pushDamageNumber(
    pending,
    {
      id: `hit-${r.hitSeq}`,
      at: { x: pos.x, y: pos.y + yOffset, z: pos.z },
      amount: Math.round(amount),
      ...(opts?.kind !== undefined ? { kind: opts.kind } : {}),
      ...(opts?.color !== undefined ? { color: opts.color } : {}),
    },
    { tick: r.tick, max: 16 },
  );
  pending.length = 0;
  pending.push(...next);
}

function parkEntity(world: World, ent: Entity) {
  must(
    world.set(ent, og.Transform, {
      position: PARKED_POS,
      scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
    }),
  );
}

function showEncounterEnemies(world: World, encounter: number) {
  const spec = activeEncounterSpec(encounter);
  const activeNames = new Set(spec.enemies.map((e) => e.entityName));
  for (const name of ALL_ENEMY_ENTITIES) {
    const ent = world.find(name);
    if (ent === null) continue;
    clearStatuses(world, ent);
    if (!activeNames.has(name)) {
      parkEntity(world, ent);
    }
  }
  for (let i = 0; i < spec.enemies.length; i++) {
    const enemySpec = spec.enemies[i]!;
    const ent = world.find(enemySpec.entityName);
    if (ent === null) continue;
    const pos = enemyBasePos(encounter, i);
    const scale = spec.enemies.length > 1 && i === 0 ? 0.92 : 1.0;
    must(
      world.set(ent, og.Transform, {
        position: pos,
        scale: { x: scale, y: scale, z: scale },
      }),
    );
    must(world.set(ent, og.Health, { value: enemySpec.maxHp, max: enemySpec.maxHp, dead: false }));
  }
}

function effectiveMaxEnergy(world: World, r: RunState): number {
  const statVal = Math.round(readStat(world, "stat-energy", BASE_ENERGY));
  const relicFloor = r.relicKind === RELIC_LANTERN ? BASE_ENERGY + 1 : BASE_ENERGY;
  return Math.max(1, statVal, relicFloor);
}

function effectiveHeroStrength(world: World, r: RunState): number {
  const statVal = Math.round(readStat(world, "stat-strength", 0));
  const relicFloor = r.relicKind === RELIC_EMBLEM ? 2 : 0;
  return Math.max(0, statVal, relicFloor);
}

function beginEncounter(world: World, r: RunState, encounter: number) {
  const hero = world.find("kit-hero")!;
  clearStatuses(world, hero);
  must(world.set(hero, og.Transform, { position: HERO_BASE }));

  r.encounter = encounter;
  r.turn = 1;
  r.phase = PHASE_COMBAT;
  r.beatKind = BEAT_IDLE;
  r.beatTicks = 0;
  r.maxEnergy = effectiveMaxEnergy(world, r);
  r.energy = r.maxEnergy;
  r.heroBlock = 0;
  r.enemyBlock0 = 0;
  r.enemyBlock1 = 0;
  r.targetEnemy = 0;
  r.intentStep = 0;
  r.selectedSlot = NONE_SLOT;
  r.openPile = 0;
  r.heroLunge = 0;
  r.enemyLunge0 = 0;
  r.enemyLunge1 = 0;
  r.rewardOffers = [];
  r.hand = [];
  r.discardPile = [];
  r.exhaustPile = [];
  r.drawPile = shuffleNumbers(world, r.deck);
  showEncounterEnemies(world, encounter);
  drawCards(world, r, DRAW_PER_TURN);
}

function rollRewardOffers(world: World, catalog: readonly CardData[]): number[] {
  const pool = catalog.filter((c) => c.rewardPool > 0).map((c) => c.rowIndex);
  const shuffled = shuffleNumbers(world, pool);
  return shuffled.slice(0, 3);
}

function dealBlockedDamage(
  world: World,
  target: Entity,
  source: Entity,
  rawDamage: number,
  currentBlock: number,
  r: RunState,
  pending: FloatingNumber[],
  pos: Vector3,
  hitColor: { r: number; g: number; b: number },
  isHeroTarget: boolean,
): { remainingBlock: number; hpDamage: number } {
  const absorbed = Math.min(currentBlock, rawDamage);
  const remainingBlock = currentBlock - absorbed;
  const hpDamage = rawDamage - absorbed;
  if (hpDamage > 0) {
    og.combat.damage(world, { target, amount: hpDamage, source, bypassInvulnerability: true });
    flashEntity(world, target, hitColor);
    spawnVfx(world, "hit-spark", vfxPoint(pos), {
      scale: hpDamage >= 10 ? 1.2 : 0.9,
      tint: hitColor,
    });
    playSfx(world, isHeroTarget ? "hurt" : "hit", { pitch: hpDamage >= 10 ? 0.9 : 1.05 });
    addFloatingHit(r, pending, pos, hpDamage, hpDamage >= 10 ? { kind: "crit" } : undefined);
  } else if (absorbed > 0) {
    flashEntity(world, target, { r: 0.45, g: 0.78, b: 1.0 });
    spawnVfx(world, "burst-ring", vfxPoint(pos), {
      scale: 0.85,
      tint: { r: 0.45, g: 0.78, b: 1.0 },
    });
    playSfx(world, "shield", { pitch: 1.15 });
  }
  return { remainingBlock, hpDamage };
}

function handleEnemyDeaths(world: World, r: RunState): boolean {
  const spec = activeEncounterSpec(r.encounter);
  let aliveCount = 0;
  for (let i = 0; i < spec.enemies.length; i++) {
    const ent = enemyEntityAt(world, r.encounter, i);
    if (ent === null) continue;
    const hp = must(world.get(ent, og.Health));
    if (hp.value <= 0 || hp.dead) {
      const tr = world.get(ent, og.Transform);
      const wasVisible = tr.ok && tr.value.scale.x > 0.05;
      if (wasVisible) {
        clearStatuses(world, ent);
        setEnemyBlock(r, i, 0);
        const pos = enemyBasePos(r.encounter, i);
        spawnVfx(world, "burst-ring", vfxPoint(pos), {
          scale: 1.35,
          tint: { r: 1.0, g: 0.46, b: 0.22 },
        });
        playSfx(world, "kill");
        og.camera.punch(world, 0.14);
        parkEntity(world, ent);
      }
    } else {
      aliveCount++;
    }
  }
  ensureValidTarget(world, r);
  if (aliveCount === 0 && r.phase === PHASE_COMBAT && r.beatKind !== BEAT_VICTORY) {
    r.beatKind = BEAT_VICTORY;
    r.beatTicks = BEAT_PAUSE_TICKS;
    r.selectedSlot = NONE_SLOT;
    r.openPile = 0;
    og.assert.reachable("encounter cleared");
    return true;
  }
  return false;
}

function checkHeroDefeat(world: World, r: RunState): boolean {
  const hero = world.find("kit-hero")!;
  const heroHp = must(world.get(hero, og.Health));
  if (heroHp.value <= 0 || heroHp.dead) {
    if (r.phase === PHASE_COMBAT && r.beatKind !== BEAT_DEFEAT) {
      r.beatKind = BEAT_DEFEAT;
      r.beatTicks = BEAT_PAUSE_TICKS;
      r.selectedSlot = NONE_SLOT;
      r.openPile = 0;
    }
    return true;
  }
  return false;
}

/**
 * Turn-boundary Poison tick (strictly once per affected unit's turn start).
 * Deals direct HP damage equal to current Poison stacks, then decrements stacks by 1.
 */
function resolvePoisonTick(
  world: World,
  r: RunState,
  target: Entity,
  source: Entity,
  pos: Vector3,
  pending: FloatingNumber[],
): boolean {
  const stacks = statusStacks(world, target, "poison");
  if (stacks <= 0) return false;
  og.combat.damage(world, {
    target,
    amount: stacks,
    source,
    bypassInvulnerability: true,
  });
  decrementStatus(world, target, "poison", 1);
  r.statusTicks++;
  flashEntity(world, target, { r: 0.3, g: 0.96, b: 0.36 });
  spawnVfx(world, "hit-spark", vfxPoint(pos), {
    scale: 0.95,
    tint: { r: 0.3, g: 0.96, b: 0.36 },
  });
  playSfx(world, "hit", { pitch: 0.78, gain: 0.78 });
  addFloatingHit(r, pending, pos, stacks, { color: "#4ade80" });
  og.assert.reachable("status ticked");
  return true;
}

function computeHeroAttackDamage(world: World, r: RunState, baseDamage: number): number {
  if (baseDamage <= 0) return 0;
  const hero = world.find("kit-hero")!;
  const fury = statusStacks(world, hero, "fury");
  const strength = effectiveHeroStrength(world, r);
  const weak = statusStacks(world, hero, "weak");
  const raw = baseDamage + fury + strength;
  return weak > 0 ? Math.max(1, Math.floor(raw * 0.75)) : raw;
}

function playCardAt(
  world: World,
  r: RunState,
  handIndex: number,
  catalog: readonly CardData[],
  pending: FloatingNumber[],
): boolean {
  if (r.phase !== PHASE_COMBAT || r.beatKind !== BEAT_IDLE || r.ended > 0) return false;
  if (handIndex < 0 || handIndex >= r.hand.length) return false;
  const rowIndex = r.hand[handIndex]!;
  const card = catalog[rowIndex];
  if (!card || r.energy < card.cost) return false;

  const hero = world.find("kit-hero")!;
  const targetSlot = ensureValidTarget(world, r);
  const living = livingEnemySlots(world, r.encounter);
  if (living.length === 0) return false;

  r.energy -= card.cost;
  r.cardsPlayed++;
  r.selectedSlot = NONE_SLOT;
  r.openPile = 0;

  const nextHand = [...r.hand];
  nextHand.splice(handIndex, 1);
  r.hand = nextHand;

  // Power cards (and exhaust-flagged cards) exhaust for the encounter instead of cycling into discard.
  const exhausts = card.cardType === "power" || card.exhaust > 0;
  if (exhausts) {
    r.exhaustPile = [...r.exhaustPile, rowIndex];
    r.exhaustedTotal++;
    og.assert.reachable("power card exhausted");
  } else {
    r.discardPile = [...r.discardPile, rowIndex];
  }

  playSfx(world, "card");
  og.assert.reachable("card played");

  const targetSlots = card.aoe > 0 ? living : [targetSlot];
  if (card.aoe > 0) {
    r.aoePlays++;
    og.assert.reachable("aoe card played");
  }

  if (card.damage > 0) {
    const totalDamage = computeHeroAttackDamage(world, r, card.damage);
    r.heroLunge = 1.0;
    playSfx(world, "slash", { pitch: card.aoe > 0 ? 0.88 : 1.05 });
    og.camera.punch(world, totalDamage >= 10 || card.aoe > 0 ? 0.11 : 0.06);
    og.camera.shake(world, totalDamage >= 10 || card.aoe > 0 ? 0.22 : 0.12);
    if (card.aoe > 0) {
      spawnVfx(world, "burst-ring", vfxPoint(ENEMY_SINGLE_BASE), {
        scale: 1.55,
        tint: { r: 1.0, g: 0.74, b: 0.28 },
      });
    }
    for (const slot of targetSlots) {
      const enemyEnt = enemyEntityAt(world, r.encounter, slot);
      if (enemyEnt === null) continue;
      const pos = enemyBasePos(r.encounter, slot);
      spawnVfx(world, "slash-arc", vfxPoint(pos), {
        scale: card.aoe > 0 ? 1.25 : 1.0,
        tint: { r: 1.0, g: 0.88, b: 0.65 },
      });
      const result = dealBlockedDamage(
        world,
        enemyEnt,
        hero,
        totalDamage,
        getEnemyBlock(r, slot),
        r,
        pending,
        pos,
        { r: 1.0, g: 0.92, b: 0.85 },
        false,
      );
      setEnemyBlock(r, slot, result.remainingBlock);
    }
    og.assert.reachable("attack card played");
  }

  if (card.block > 0) {
    r.heroBlock += card.block;
    flashEntity(world, hero, { r: 0.35, g: 0.72, b: 1.0 });
    spawnVfx(world, "burst-ring", vfxPoint(HERO_BASE), {
      scale: 0.95,
      tint: { r: 0.35, g: 0.72, b: 1.0 },
    });
    playSfx(world, "shield");
    og.camera.punch(world, 0.04);
    og.assert.reachable("block card played");
  }

  if (card.heal > 0) {
    og.combat.heal(world, { target: hero, amount: card.heal });
    flashEntity(world, hero, { r: 0.3, g: 0.95, b: 0.55 });
    spawnVfx(world, "pickup-burst", vfxPoint(HERO_BASE), {
      scale: 1.05,
      tint: { r: 0.3, g: 0.95, b: 0.55 },
    });
    playSfx(world, "pickup");
    addFloatingHit(r, pending, HERO_BASE, card.heal, { kind: "heal" });
    og.assert.reachable("heal card played");
  }

  if (card.energyGain > 0) {
    r.energy += card.energyGain;
    flashEntity(world, hero, { r: 1.0, g: 0.85, b: 0.25 });
    spawnVfx(world, "pickup-burst", vfxPoint(HERO_BASE), {
      scale: 0.95,
      tint: { r: 1.0, g: 0.85, b: 0.25 },
    });
    playSfx(world, "pickup", { pitch: 1.2 });
    og.assert.reachable("energy card played");
  }

  if (card.statusKind && card.statusStacks > 0) {
    if (card.statusKind === "fury") {
      applyStatus(world, hero, "fury", card.statusStacks);
      flashEntity(world, hero, { r: 1.0, g: 0.55, b: 0.15 });
      spawnVfx(world, "burst-ring", vfxPoint(HERO_BASE), {
        scale: 1.15,
        tint: { r: 1.0, g: 0.55, b: 0.15 },
      });
      playSfx(world, "upgrade", { pitch: 1.05 });
    } else {
      for (const slot of targetSlots) {
        const enemyEnt = enemyEntityAt(world, r.encounter, slot);
        if (enemyEnt === null || !isEnemyAlive(world, r.encounter, slot)) continue;
        applyStatus(world, enemyEnt, card.statusKind, card.statusStacks);
        if (card.statusKind === "poison") {
          flashEntity(world, enemyEnt, { r: 0.32, g: 0.96, b: 0.38 });
        }
      }
    }
  }

  if (card.draw > 0) {
    drawCards(world, r, card.draw);
    og.assert.reachable("draw card played");
  }

  handleEnemyDeaths(world, r);
  return true;
}

function resolveEnemyAction(
  world: World,
  r: RunState,
  slotIndex: number,
  pending: FloatingNumber[],
) {
  if (!isEnemyAlive(world, r.encounter, slotIndex)) return;
  const hero = world.find("kit-hero")!;
  const enemyEnt = enemyEntityAt(world, r.encounter, slotIndex)!;
  const enemySpec = activeEncounterSpec(r.encounter).enemies[slotIndex]!;
  const intent = enemySpec.intents[r.intentStep % enemySpec.intents.length]!;
  const enemyPos = enemyBasePos(r.encounter, slotIndex);

  const weak = statusStacks(world, enemyEnt, "weak");
  const enemyFury = statusStacks(world, enemyEnt, "fury");

  if (intent.kind === "attack" || intent.kind === "venom") {
    const base = intent.value + enemyFury;
    const dmg = weak > 0 ? Math.max(1, Math.floor(base * 0.75)) : base;
    setEnemyLunge(r, slotIndex, 1.0);
    og.camera.shake(world, 0.2);
    spawnVfx(world, "slash-arc", vfxPoint(HERO_BASE), {
      scale: 0.95,
      tint: intent.kind === "venom" ? { r: 0.35, g: 0.95, b: 0.4 } : { r: 1.0, g: 0.35, b: 0.3 },
    });
    const res = dealBlockedDamage(
      world,
      hero,
      enemyEnt,
      dmg,
      r.heroBlock,
      r,
      pending,
      HERO_BASE,
      { r: 1.0, g: 0.28, b: 0.25 },
      true,
    );
    r.heroBlock = res.remainingBlock;
    if (intent.kind === "venom" && intent.statusStacks) {
      applyStatus(world, hero, "poison", intent.statusStacks);
    }
  } else if (intent.kind === "hex") {
    setEnemyBlock(r, slotIndex, getEnemyBlock(r, slotIndex) + intent.value);
    if (intent.statusStacks) applyStatus(world, hero, "weak", intent.statusStacks);
    flashEntity(world, enemyEnt, { r: 0.72, g: 0.38, b: 1.0 });
    spawnVfx(world, "burst-ring", vfxPoint(HERO_BASE), {
      scale: 0.95,
      tint: { r: 0.72, g: 0.38, b: 1.0 },
    });
    playSfx(world, "shield", { pitch: 0.8 });
  } else if (intent.kind === "defend") {
    setEnemyBlock(r, slotIndex, getEnemyBlock(r, slotIndex) + intent.value);
    flashEntity(world, enemyEnt, { r: 0.55, g: 0.76, b: 1.0 });
    spawnVfx(world, "burst-ring", vfxPoint(enemyPos), {
      scale: 0.95,
      tint: { r: 0.55, g: 0.76, b: 1.0 },
    });
    playSfx(world, "shield");
  } else if (intent.kind === "buff") {
    setEnemyBlock(r, slotIndex, getEnemyBlock(r, slotIndex) + intent.value);
    if (intent.statusStacks) applyStatus(world, enemyEnt, "fury", intent.statusStacks);
    flashEntity(world, enemyEnt, { r: 1.0, g: 0.6, b: 0.2 });
    spawnVfx(world, "burst-ring", vfxPoint(enemyPos), {
      scale: 1.15,
      tint: { r: 1.0, g: 0.6, b: 0.2 },
    });
    playSfx(world, "upgrade", { pitch: 0.88 });
  }
}

function endPlayerTurn(world: World, r: RunState, pending: FloatingNumber[]) {
  if (r.phase !== PHASE_COMBAT || r.beatKind !== BEAT_IDLE || r.ended > 0) return;
  const hero = world.find("kit-hero")!;

  // Discard remaining hand.
  if (r.hand.length > 0) {
    r.discardPile = [...r.discardPile, ...r.hand];
    r.hand = [];
  }
  r.selectedSlot = NONE_SLOT;
  r.openPile = 0;

  // Hero's Weak expires at the end of the player's turn.
  decrementStatus(world, hero, "weak", 1);

  // Start of enemy turn: reset enemy blocks and resolve turn-boundary Poison on living enemies.
  const spec = activeEncounterSpec(r.encounter);
  for (let i = 0; i < spec.enemies.length; i++) {
    if (!isEnemyAlive(world, r.encounter, i)) continue;
    setEnemyBlock(r, i, 0);
    const enemyEnt = enemyEntityAt(world, r.encounter, i)!;
    resolvePoisonTick(world, r, enemyEnt, hero, enemyBasePos(r.encounter, i), pending);
  }

  og.assert.reachable("turn ended");

  if (handleEnemyDeaths(world, r)) return;

  // Resolve the first living enemy immediately, then pause 0.43s before 2nd enemy or next draw.
  const living = livingEnemySlots(world, r.encounter);
  if (living.length === 0) return;

  const firstSlot = living[0]!;
  resolveEnemyAction(world, r, firstSlot, pending);
  if (checkHeroDefeat(world, r)) return;

  if (living.length > 1) {
    r.beatKind = BEAT_ENEMY_1;
    r.beatTicks = BEAT_PAUSE_TICKS;
  } else {
    r.beatKind = BEAT_NEXT_TURN;
    r.beatTicks = BEAT_PAUSE_TICKS;
  }
}

function finishVictoryBeat(world: World, r: RunState, catalog: readonly CardData[]) {
  const hero = world.find("kit-hero")!;
  clearStatuses(world, hero);
  for (const name of ALL_ENEMY_ENTITIES) {
    const ent = world.find(name);
    if (ent !== null) clearStatuses(world, ent);
  }
  if (r.encounter + 1 >= ENCOUNTERS.length) {
    r.phase = PHASE_ENDED;
    r.ended = 1;
    const heroHp = must(world.get(hero, og.Health));
    const score =
      (r.encounter + 1) * 300 +
      Math.round(heroHp.value) * 10 +
      r.rewardsDrafted * 50 +
      r.campfiresDone * 40;
    const saved = recordBestScore(world, score);
    playSfx(world, "win");
    og.assert.reachable("run victory");
    finishKitRun(world, {
      won: true,
      title: "kit.card.victory",
      grade: heroHp.value >= 28 ? "S" : heroHp.value >= 16 ? "A" : "B",
      score,
      best: saved.best,
      stats: [
        { id: "encounters", name: "kit.card.stat.encounters", value: ENCOUNTERS.length, best: saved.isNewBest },
        { id: "cards", name: "kit.card.stat.cardsPlayed", value: r.cardsPlayed, best: false },
        { id: "turns", name: "kit.card.stat.turns", value: r.totalTurns, best: false },
        { id: "deck", name: "kit.card.stat.deckSize", value: r.deck.length, best: false },
      ],
    });
  } else {
    r.phase = PHASE_REWARD;
    r.selectedSlot = 0;
    r.rewardOffers = rollRewardOffers(world, catalog);
    og.assert.reachable("reward draft opened");
  }
}

function finishDefeatBeat(world: World, r: RunState) {
  const hero = world.find("kit-hero")!;
  clearStatuses(world, hero);
  for (const name of ALL_ENEMY_ENTITIES) {
    const ent = world.find(name);
    if (ent !== null) clearStatuses(world, ent);
  }
  r.phase = PHASE_ENDED;
  r.ended = 2;
  const score = r.encounter * 300 + r.cardsPlayed * 10;
  const saved = recordBestScore(world, score);
  playSfx(world, "lose");
  og.assert.reachable("run defeat");
  finishKitRun(world, {
    won: false,
    title: "kit.card.defeat",
    grade: "",
    score,
    best: saved.best,
    stats: [
      { id: "encounters", name: "kit.card.stat.encounters", value: r.encounter, best: false },
      { id: "cards", name: "kit.card.stat.cardsPlayed", value: r.cardsPlayed, best: false },
    ],
  });
}

function startNextPlayerTurn(world: World, r: RunState, pending: FloatingNumber[]) {
  const hero = world.find("kit-hero")!;
  const spec = activeEncounterSpec(r.encounter);
  for (let i = 0; i < spec.enemies.length; i++) {
    const ent = enemyEntityAt(world, r.encounter, i);
    if (ent !== null && isEnemyAlive(world, r.encounter, i)) {
      decrementStatus(world, ent, "weak", 1);
    }
  }

  r.heroBlock = 0;

  // Start of player turn: resolve turn-boundary Poison on hero.
  const living = livingEnemySlots(world, r.encounter);
  const poisonSrc = living.length > 0 ? enemyEntityAt(world, r.encounter, living[0]!) ?? hero : hero;
  resolvePoisonTick(world, r, hero, poisonSrc, HERO_BASE, pending);
  if (checkHeroDefeat(world, r)) return;

  r.intentStep++;
  r.turn++;
  r.totalTurns++;
  r.maxEnergy = effectiveMaxEnergy(world, r);
  r.energy = r.maxEnergy;
  drawCards(world, r, DRAW_PER_TURN);
  playSfx(world, "card");
}

function pickReward(world: World, r: RunState, offerIndex: number) {
  if (r.phase !== PHASE_REWARD || r.ended > 0) return;
  if (offerIndex >= 0 && offerIndex < r.rewardOffers.length) {
    const cardRowIndex = r.rewardOffers[offerIndex]!;
    r.deck = [...r.deck, cardRowIndex];
    r.rewardsDrafted++;
    playSfx(world, "pickup");
    spawnVfx(world, "pickup-burst", vfxPoint(HERO_BASE), {
      scale: 1.0,
      tint: { r: 1.0, g: 0.85, b: 0.32 },
    });
    og.assert.reachable("reward card drafted");
  } else {
    playSfx(world, "ui");
    og.assert.reachable("reward skipped");
  }
  r.rewardOffers = [];

  // After Encounter 1, open the Spire Campfire (Heal OR Forge Relic via og.Stat/og.Modifier).
  if (r.encounter === 0 && r.campfiresDone === 0) {
    r.phase = PHASE_CAMPFIRE;
    r.selectedSlot = 0;
    og.assert.reachable("campfire opened");
  } else {
    beginEncounter(world, r, r.encounter + 1);
  }
}

function pickCampfire(world: World, r: RunState, choiceIndex: number, pending: FloatingNumber[]) {
  if (r.phase !== PHASE_CAMPFIRE || r.ended > 0) return;
  const hero = world.find("kit-hero")!;
  if (choiceIndex === 0) {
    // Campfire Rest: Heal +10 HP
    og.combat.heal(world, { target: hero, amount: CAMPFIRE_HEAL });
    flashEntity(world, hero, { r: 0.3, g: 0.95, b: 0.55 });
    spawnVfx(world, "pickup-burst", vfxPoint(HERO_BASE), {
      scale: 1.2,
      tint: { r: 0.3, g: 0.95, b: 0.55 },
    });
    playSfx(world, "pickup");
    addFloatingHit(r, pending, HERO_BASE, CAMPFIRE_HEAL, { kind: "heal" });
    r.campfiresDone++;
    og.assert.reachable("campfire rested");
  } else if (choiceIndex === 1 || choiceIndex === 2) {
    if (choiceIndex === 1) {
      // Sunstone Lantern: +1 Max Energy via og.Modifier
      addStatModifier(world, hero, "stat-energy", 1);
      r.relicKind = RELIC_LANTERN;
      flashEntity(world, hero, { r: 1.0, g: 0.84, b: 0.25 });
      spawnVfx(world, "burst-ring", vfxPoint(HERO_BASE), {
        scale: 1.25,
        tint: { r: 1.0, g: 0.84, b: 0.25 },
      });
    } else {
      // Forge Emblem: +2 Strength via og.Modifier
      addStatModifier(world, hero, "stat-strength", 2);
      r.relicKind = RELIC_EMBLEM;
      flashEntity(world, hero, { r: 1.0, g: 0.45, b: 0.18 });
      spawnVfx(world, "burst-ring", vfxPoint(HERO_BASE), {
        scale: 1.25,
        tint: { r: 1.0, g: 0.45, b: 0.18 },
      });
    }
    playSfx(world, "upgrade");
    r.campfiresDone++;
    og.assert.reachable("relic forged");
  } else {
    playSfx(world, "ui");
  }
  beginEncounter(world, r, r.encounter + 1);
}

function buildStatusBadges(world: World, target: Entity, strengthBonus = 0): StatusBadgeView[] {
  const out: StatusBadgeView[] = [];
  if (strengthBonus > 0) {
    out.push({ id: "strength", icon: "sword", labelKey: "kit.card.status.strength", stacks: strengthBonus, tone: "boon" });
  }
  const poison = statusStacks(world, target, "poison");
  if (poison > 0) {
    out.push({ id: "poison", icon: "potion", labelKey: "kit.card.status.poison", stacks: poison, tone: "harm" });
  }
  const weak = statusStacks(world, target, "weak");
  if (weak > 0) {
    out.push({ id: "weak", icon: "skull", labelKey: "kit.card.status.weak", stacks: weak, tone: "harm" });
  }
  const fury = statusStacks(world, target, "fury");
  if (fury > 0) {
    out.push({ id: "fury", icon: "fire", labelKey: "kit.card.status.fury", stacks: fury, tone: "boon" });
  }
  return out;
}

function buildPileEntries(pile: readonly number[], catalog: readonly CardData[]): PileEntryView[] {
  const counts = new Map<number, number>();
  for (const rowIndex of pile) {
    counts.set(rowIndex, (counts.get(rowIndex) ?? 0) + 1);
  }
  const rows: PileEntryView[] = [];
  for (const [rowIndex, copies] of counts) {
    const c = catalog[rowIndex];
    if (!c) continue;
    rows.push({
      id: c.id,
      nameKey: c.nameKey,
      cost: `${c.cost}`,
      type: c.cardType,
      rarity: c.rarity,
      copies,
    });
  }
  rows.sort((a, b) => Number(a.cost) - Number(b.cost) || a.id.localeCompare(b.id));
  return rows;
}

function intentIconFor(kind: IntentKind): string {
  switch (kind) {
    case "attack":
      return "sword";
    case "venom":
      return "potion";
    case "buff":
      return "fire";
    case "hex":
      return "skull";
    default:
      return "shield";
  }
}

function syncHits(world: World, pendingHits: readonly FloatingNumber[]) {
  const scope = og.ui.scope(world, "kit");
  const hitsStore = cardHits(world);
  const prev = scope.get(hitsStore);
  if (prev.length === 0 && pendingHits.length === 0) return;
  const aged = stepDamageNumbers(prev, 1);
  const merged = pendingHits.length > 0 ? [...aged, ...pendingHits].slice(-16) : aged;
  must(hitsStore.set(merged));
}

function syncHud(
  world: World,
  r: RunState,
  catalog: readonly CardData[],
) {
  const hero = world.find("kit-hero")!;
  const heroHp = must(world.get(hero, og.Health));
  const heroStrength = effectiveHeroStrength(world, r);
  const spec = activeEncounterSpec(r.encounter);
  const targetSlot = ensureValidTarget(world, r);

  const enemies: EnemySlotView[] = spec.enemies.map((enemySpec, slotIndex) => {
    const ent = enemyEntityAt(world, r.encounter, slotIndex);
    const hp = ent ? must(world.get(ent, og.Health)) : { value: 0, max: enemySpec.maxHp, dead: true };
    const alive = !hp.dead && hp.value > 0;
    const intent = enemySpec.intents[r.intentStep % enemySpec.intents.length]!;
    const weak = ent && alive ? statusStacks(world, ent, "weak") : 0;
    const fury = ent && alive ? statusStacks(world, ent, "fury") : 0;
    const intentValue =
      intent.kind === "attack" || intent.kind === "venom"
        ? weak > 0
          ? Math.max(1, Math.floor((intent.value + fury) * 0.75))
          : intent.value + fury
        : intent.value;
    return {
      id: enemySpec.entityName,
      slotIndex,
      nameKey: enemySpec.nameKey,
      hp: Math.max(0, Math.round(hp.value)),
      maxHp: Math.max(1, Math.round(hp.max)),
      block: alive ? getEnemyBlock(r, slotIndex) : 0,
      alive,
      targeted: alive && slotIndex === targetSlot,
      intentKind: intent.kind,
      intentKey: `kit.card.intent.${intent.kind}`,
      intentValue,
      intentIcon: intentIconFor(intent.kind),
      statuses: ent && alive ? buildStatusBadges(world, ent) : [],
    };
  });

  const canAct = r.phase === PHASE_COMBAT && r.beatKind === BEAT_IDLE && r.ended === 0;
  const n = r.hand.length;
  const handViews: CardSlotView[] = r.hand.map((rowIndex, handIndex) => {
    const c = catalog[rowIndex]!;
    const affordable = r.energy >= c.cost;
    const playable = canAct && affordable;
    const reasonKey = !canAct
      ? "kit.card.reason.busy"
      : !affordable
        ? "kit.card.reason.energy"
        : "";
    const at = n <= 1 ? 0 : -1 + (2 * handIndex) / (n - 1);
    return {
      id: `hand-${handIndex}-${c.id}`,
      handIndex,
      keyHint: `${handIndex + 1}`,
      nameKey: c.nameKey,
      textKey: c.textKey,
      effectiveDamage: computeHeroAttackDamage(world, r, c.damage),
      icon: c.icon,
      type: c.cardType,
      typeKey: `kit.card.type.${c.cardType}`,
      rarity: c.rarity,
      cost: c.cost,
      playable,
      reasonKey,
      at,
    };
  });

  const rewardViews: CardRewardOfferView[] = r.rewardOffers.map((rowIndex, offerIndex) => {
    const c = catalog[rowIndex]!;
    return {
      id: `offer-${offerIndex}-${c.id}`,
      offerIndex,
      keyHint: `${offerIndex + 1}`,
      nameKey: c.nameKey,
      textKey: c.textKey,
      effectiveDamage: c.damage + heroStrength,
      icon: c.icon,
      type: c.cardType,
      typeKey: `kit.card.type.${c.cardType}`,
      rarity: c.rarity,
      cost: c.cost,
    };
  });

  let selectedCard = "";
  if (r.phase === PHASE_COMBAT && r.selectedSlot < handViews.length) {
    selectedCard = handViews[r.selectedSlot]!.id;
  } else if (r.phase === PHASE_REWARD && r.selectedSlot < rewardViews.length) {
    selectedCard = rewardViews[r.selectedSlot]!.id;
  } else if (r.phase === PHASE_CAMPFIRE && r.selectedSlot < CAMPFIRE_OFFERS.length) {
    selectedCard = CAMPFIRE_OFFERS[r.selectedSlot]!.id;
  }

  const openPile: "" | "draw" | "discard" | "exhaust" =
    r.openPile === 1 ? "draw" : r.openPile === 2 ? "discard" : r.openPile === 3 ? "exhaust" : "";
  const pileSource =
    r.openPile === 1 ? r.drawPile : r.openPile === 2 ? r.discardPile : r.openPile === 3 ? r.exhaustPile : [];
  const pileEntries = openPile ? buildPileEntries(pileSource, catalog) : [];

  const relicNameKey =
    r.relicKind === RELIC_LANTERN
      ? "kit.card.relic.lantern.name"
      : r.relicKind === RELIC_EMBLEM
        ? "kit.card.relic.emblem.name"
        : "";
  const relicIcon = r.relicKind === RELIC_LANTERN ? "bolt" : r.relicKind === RELIC_EMBLEM ? "fire" : "";

  must(
    cardHud(world).set({
      encounter: r.encounter + 1,
      encounterCount: ENCOUNTERS.length,
      turn: r.turn,
      phase:
        r.phase === PHASE_COMBAT
          ? "combat"
          : r.phase === PHASE_REWARD
            ? "reward"
            : r.phase === PHASE_CAMPFIRE
              ? "campfire"
              : "ended",
      enemyTurn: r.beatKind !== BEAT_IDLE,
      heroHp: Math.max(0, Math.round(heroHp.value)),
      heroMaxHp: Math.max(1, Math.round(heroHp.max)),
      heroBlock: r.heroBlock,
      heroStrength,
      heroStatuses: buildStatusBadges(world, hero, heroStrength),
      relicNameKey,
      relicIcon,
      enemies,
      targetEnemy: targetSlot,
      energy: r.energy,
      maxEnergy: r.maxEnergy,
      drawCount: r.drawPile.length,
      discardCount: r.discardPile.length,
      exhaustCount: r.exhaustPile.length,
      deckCount: r.deck.length,
      selectedCard,
      hand: handViews,
      rewardOffers: rewardViews,
      campfireOffers: CAMPFIRE_OFFERS,
      openPile,
      pileEntries,
    }),
  );
}

function cycleSelection(r: RunState, count: number, delta: number) {
  if (count <= 0) {
    r.selectedSlot = NONE_SLOT;
    return;
  }
  if (r.selectedSlot >= count) {
    r.selectedSlot = delta > 0 ? 0 : count - 1;
  } else {
    r.selectedSlot = (r.selectedSlot + delta + count) % count;
  }
}

const CardBattle = defineSystem(
  "KitCardBattle",
  {
    state: "session",
    value: "playing",
    after: ["og.abilities"],
    reads: [og.Input, CardUiEvent, og.AbilityEntities],
    writes: [
      Run,
      ShellAction,
      og.Rng,
      og.Transform,
      og.Sprite,
      og.Model,
      og.Camera,
      og.Parent,
      og.Health,
      og.Hurt,
      og.Damaged,
      og.Died,
      og.Status,
      og.Stat,
      og.Modifier,
      og.Vfx,
    ],
  },
  (_q, time, world) => {
    const r = must(world.resource(Run)) as unknown as RunState;
    r.tick++;
    if (r.tick === 1) must(cardHits(world).set([]));
    if (r.tick <= 2) syncBestScore(world);
    const catalog = getCardCatalog(world);
    const hero = world.find("kit-hero")!;
    const pendingHits: FloatingNumber[] = [];
    let dirty = r.hudSyncTicks > 0 || r.tick <= 2;

    // Keep maxEnergy synchronized with live og.Stat (includes Relic og.Modifier).
    const liveMaxEnergy = effectiveMaxEnergy(world, r);
    if (liveMaxEnergy !== r.maxEnergy) {
      r.maxEnergy = liveMaxEnergy;
      dirty = true;
    }

    // Animate deterministic hero & enemy lunge arcs.
    if (r.heroLunge > 0) {
      r.heroLunge = Math.max(0, r.heroLunge - time.scaledDt * 4.5);
      const offset = math.sin(r.heroLunge * Math.PI) * 1.15;
      must(
        world.set(hero, og.Transform, {
          position: { x: HERO_BASE.x + offset, y: HERO_BASE.y, z: HERO_BASE.z },
        }),
      );
    }
    const spec = activeEncounterSpec(r.encounter);
    for (let slot = 0; slot < spec.enemies.length; slot++) {
      const lunge = slot === 0 ? r.enemyLunge0 : r.enemyLunge1;
      if (lunge > 0) {
        const nextLunge = Math.max(0, lunge - time.scaledDt * 4.5);
        setEnemyLunge(r, slot, nextLunge);
        const ent = enemyEntityAt(world, r.encounter, slot);
        if (ent !== null && isEnemyAlive(world, r.encounter, slot)) {
          const base = enemyBasePos(r.encounter, slot);
          const offset = math.sin(nextLunge * Math.PI) * 1.15;
          must(
            world.set(ent, og.Transform, {
              position: { x: base.x - offset, y: base.y, z: base.z },
            }),
          );
        }
      }
    }

    if (r.ended > 0) {
      syncHits(world, pendingHits);
      if (dirty) {
        if (r.hudSyncTicks > 0) r.hudSyncTicks--;
        syncHud(world, r, catalog);
      }
      return;
    }

    // Step deterministic tick-counted combat animation beats (enemy turn & defeat pauses).
    if (r.beatKind !== BEAT_IDLE) {
      if (r.beatTicks > 0) {
        r.beatTicks--;
      }
      if (r.beatTicks === 0) {
        const kind = r.beatKind;
        r.beatKind = BEAT_IDLE;
        if (kind === BEAT_ENEMY_1) {
          resolveEnemyAction(world, r, 1, pendingHits);
          if (!checkHeroDefeat(world, r)) {
            r.beatKind = BEAT_NEXT_TURN;
            r.beatTicks = BEAT_PAUSE_TICKS;
          }
        } else if (kind === BEAT_NEXT_TURN) {
          startNextPlayerTurn(world, r, pendingHits);
        } else if (kind === BEAT_VICTORY) {
          finishVictoryBeat(world, r, catalog);
        } else if (kind === BEAT_DEFEAT) {
          finishDefeatBeat(world, r);
        }
        r.hudSyncTicks = 2;
        dirty = true;
      }
      syncHits(world, pendingHits);
      if (dirty) {
        if (r.hudSyncTicks > 0) r.hudSyncTicks--;
        syncHud(world, r, catalog);
      }
      return;
    }

    // UI button / command events.
    for (const ev of world.events(CardUiEvent)) {
      if (ev.action === "play") {
        if (playCardAt(world, r, ev.index, catalog, pendingHits)) {
          r.hudSyncTicks = 2;
          dirty = true;
        }
      } else if (ev.action === "select") {
        if (r.phase === PHASE_COMBAT) {
          if (r.selectedSlot === ev.index) {
            if (playCardAt(world, r, ev.index, catalog, pendingHits)) {
              r.hudSyncTicks = 2;
              dirty = true;
            }
          } else if (ev.index < r.hand.length) {
            r.selectedSlot = ev.index;
            playSfx(world, "ui", { pitch: 1.15, gain: 0.7 });
            dirty = true;
          }
        }
      } else if (ev.action === "end-turn") {
        endPlayerTurn(world, r, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (ev.action === "pick-reward") {
        pickReward(world, r, ev.index);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (ev.action === "skip-reward") {
        pickReward(world, r, -1);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (ev.action === "pick-campfire") {
        pickCampfire(world, r, ev.index, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (ev.action === "skip-campfire") {
        pickCampfire(world, r, -1, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (ev.action === "target") {
        if (r.phase === PHASE_COMBAT && isEnemyAlive(world, r.encounter, ev.index)) {
          r.targetEnemy = ev.index;
          playSfx(world, "ui", { pitch: 1.0 });
          dirty = true;
        }
      } else if (ev.action === "open-pile") {
        r.openPile = r.openPile === ev.index ? 0 : ev.index;
        playSfx(world, "ui", { pitch: 1.05, gain: 0.7 });
        dirty = true;
      } else if (ev.action === "close-pile") {
        r.openPile = 0;
        playSfx(world, "ui", { pitch: 0.9, gain: 0.65 });
        dirty = true;
      }
    }

    // Keyboard shortcuts: 1-7 play cards in hand (or 1-3 draft rewards / campfire choices).
    for (let slot = 0; slot < MAX_HAND; slot++) {
      if (og.input.isActionJustPressed(world, `kit.card${slot + 1}`)) {
        if (r.phase === PHASE_COMBAT && r.beatKind === BEAT_IDLE) {
          if (playCardAt(world, r, slot, catalog, pendingHits)) {
            r.hudSyncTicks = 2;
            dirty = true;
          }
        } else if (r.phase === PHASE_REWARD && slot < 3) {
          pickReward(world, r, slot);
          r.hudSyncTicks = 2;
          dirty = true;
        } else if (r.phase === PHASE_CAMPFIRE && slot < 3) {
          pickCampfire(world, r, slot, pendingHits);
          r.hudSyncTicks = 2;
          dirty = true;
        }
      }
    }

    // Gamepad & Keyboard focus navigation (Left/Right / D-pad / Bumpers + Confirm A/Enter).
    if (og.input.isActionJustPressed(world, "kit.prevCard")) {
      if (r.phase === PHASE_COMBAT && r.beatKind === BEAT_IDLE) {
        cycleSelection(r, r.hand.length, -1);
        playSfx(world, "ui", { pitch: 1.1, gain: 0.65 });
        dirty = true;
      } else if (r.phase === PHASE_REWARD) {
        cycleSelection(r, r.rewardOffers.length, -1);
        playSfx(world, "ui", { pitch: 1.1, gain: 0.65 });
        dirty = true;
      } else if (r.phase === PHASE_CAMPFIRE) {
        cycleSelection(r, CAMPFIRE_OFFERS.length, -1);
        playSfx(world, "ui", { pitch: 1.1, gain: 0.65 });
        dirty = true;
      }
    }
    if (og.input.isActionJustPressed(world, "kit.nextCard")) {
      if (r.phase === PHASE_COMBAT && r.beatKind === BEAT_IDLE) {
        cycleSelection(r, r.hand.length, 1);
        playSfx(world, "ui", { pitch: 1.15, gain: 0.65 });
        dirty = true;
      } else if (r.phase === PHASE_REWARD) {
        cycleSelection(r, r.rewardOffers.length, 1);
        playSfx(world, "ui", { pitch: 1.15, gain: 0.65 });
        dirty = true;
      } else if (r.phase === PHASE_CAMPFIRE) {
        cycleSelection(r, CAMPFIRE_OFFERS.length, 1);
        playSfx(world, "ui", { pitch: 1.15, gain: 0.65 });
        dirty = true;
      }
    }
    if (og.input.isActionJustPressed(world, "kit.confirm")) {
      if (r.openPile > 0) {
        r.openPile = 0;
        playSfx(world, "ui");
        dirty = true;
      } else if (r.phase === PHASE_COMBAT && r.beatKind === BEAT_IDLE && r.hand.length > 0) {
        const slot = r.selectedSlot < r.hand.length ? r.selectedSlot : 0;
        if (playCardAt(world, r, slot, catalog, pendingHits)) {
          r.hudSyncTicks = 2;
          dirty = true;
        }
      } else if (r.phase === PHASE_REWARD && r.rewardOffers.length > 0) {
        const slot = r.selectedSlot < r.rewardOffers.length ? r.selectedSlot : 0;
        pickReward(world, r, slot);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (r.phase === PHASE_CAMPFIRE) {
        const slot = r.selectedSlot < CAMPFIRE_OFFERS.length ? r.selectedSlot : 0;
        pickCampfire(world, r, slot, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      }
    }

    // Target switching (Tab / T / pad.x) in multi-enemy encounters.
    if (og.input.isActionJustPressed(world, "kit.targetNext") && r.phase === PHASE_COMBAT) {
      const living = livingEnemySlots(world, r.encounter);
      if (living.length > 1) {
        const curIdx = living.indexOf(r.targetEnemy);
        r.targetEnemy = living[(curIdx + 1) % living.length]!;
        playSfx(world, "ui", { pitch: 1.2 });
        dirty = true;
      }
    }

    // Cancel / Back (Q / pad.b).
    if (og.input.isActionJustPressed(world, "kit.cancel")) {
      if (r.openPile > 0) {
        r.openPile = 0;
        playSfx(world, "ui");
        dirty = true;
      } else if (r.phase === PHASE_COMBAT && r.selectedSlot !== NONE_SLOT) {
        r.selectedSlot = NONE_SLOT;
        playSfx(world, "ui", { pitch: 0.85, gain: 0.6 });
        dirty = true;
      } else if (r.phase === PHASE_REWARD) {
        pickReward(world, r, -1);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (r.phase === PHASE_CAMPFIRE) {
        pickCampfire(world, r, -1, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      }
    }

    // End Turn / Skip (E / Space / pad.y).
    if (og.input.isActionJustPressed(world, "kit.endTurn")) {
      if (r.phase === PHASE_COMBAT && r.beatKind === BEAT_IDLE) {
        endPlayerTurn(world, r, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (r.phase === PHASE_REWARD) {
        pickReward(world, r, -1);
        r.hudSyncTicks = 2;
        dirty = true;
      } else if (r.phase === PHASE_CAMPFIRE) {
        pickCampfire(world, r, -1, pendingHits);
        r.hudSyncTicks = 2;
        dirty = true;
      }
    }

    syncHits(world, pendingHits);
    if (dirty) {
      if (r.hudSyncTicks > 0) r.hudSyncTicks--;
      syncHud(world, r, catalog);
    }
  },
);

function configureCamera(world: World) {
  const camera = must(world.resource(og.Camera));
  if (kitView === "top-down-2d") {
    camera.orthographic = true;
    camera.height = 10.6;
    camera.position = { x: 0, y: 0, z: 20 };
    camera.lookAt({ x: 0, y: 0, z: 0 });
    camera.background = { r: 0.05, g: 0.06, b: 0.09 };
  } else if (kitView === "isometric-2.5d") {
    camera.orthographic = false;
    camera.fov = 34;
    camera.position = { x: 0, y: 6.4, z: 9.8 };
    camera.lookAt({ x: 0, y: 0.25, z: 0.65 });
    camera.background = { r: 0.07, g: 0.09, b: 0.14 };
  } else {
    // third-person-3d: dramatic angled tabletop duel view across the hero toward the enemies
    camera.orthographic = false;
    camera.fov = 44;
    camera.position = { x: -4.2, y: 3.1, z: 6.6 };
    camera.lookAt({ x: 0.45, y: 0.5, z: 0.35 });
    camera.background = { r: 0.07, g: 0.09, b: 0.14 };
  }
}

export const kit = {
  resources: [Run],
  systems: [KitFraming, ...og.systems.combat, ...og.systems.abilities, CardBattle],
  start(world: World) {
    configureCamera(world);
    for (let i = 1; i <= MAX_HAND; i++) {
      must(
        og.input.defineAction(world, {
          name: `kit.card${i}`,
          label: `Play Card ${i}`,
          bindings: [{ control: `Digit${i}` }],
        }),
      );
    }
    must(
      og.input.defineAction(world, {
        name: "kit.prevCard",
        label: "Previous Card",
        bindings: [
          { control: "ArrowLeft" },
          { control: "KeyA" },
          { control: "pad.left" },
          { control: "pad.leftBumper" },
        ],
      }),
    );
    must(
      og.input.defineAction(world, {
        name: "kit.nextCard",
        label: "Next Card",
        bindings: [
          { control: "ArrowRight" },
          { control: "KeyD" },
          { control: "pad.right" },
          { control: "pad.rightBumper" },
        ],
      }),
    );
    must(
      og.input.defineAction(world, {
        name: "kit.confirm",
        label: "Play Selected Card",
        bindings: [{ control: "Enter" }, { control: "pad.a" }],
      }),
    );
    must(
      og.input.defineAction(world, {
        name: "kit.targetNext",
        label: "Switch Target",
        bindings: [{ control: "Tab" }, { control: "KeyT" }, { control: "pad.x" }],
      }),
    );
    must(
      og.input.defineAction(world, {
        name: "kit.cancel",
        label: "Cancel / Back",
        bindings: [{ control: "KeyQ" }, { control: "pad.b" }],
      }),
    );
    must(
      og.input.defineAction(world, {
        name: "kit.endTurn",
        label: "End Turn",
        bindings: [{ control: "KeyE" }, { control: "Space" }, { control: "pad.y" }],
      }),
    );

    must(og.table.load(world, CARDS_TABLE, CardRow));
    const catalog = getCardCatalog(world);
    const starterDeck: number[] = [];
    for (const card of catalog) {
      for (let i = 0; i < card.starterCount; i++) {
        starterDeck.push(card.rowIndex);
      }
    }

    const r = must(world.resource(Run)) as unknown as RunState;
    r.deck = starterDeck;
    r.relicKind = RELIC_NONE;
    r.campfiresDone = 0;
    r.cardsPlayed = 0;
    r.totalTurns = 1;
    r.statusTicks = 0;
    r.rewardsDrafted = 0;
    r.exhaustedTotal = 0;
    r.aoePlays = 0;
    r.ended = 0;
    r.hitSeq = 0;
    r.tick = 0;
    r.hudSyncTicks = 2;
    syncBestScore(world);
    cardHits(world);
    cardHud(world);
    beginEncounter(world, r, 0);
    syncHud(world, r, catalog);
  },
  commands: {
    card_play: (world: World, args: readonly string[]) => {
      const idx = Number.parseInt(args[0] ?? "0", 10);
      sendCardUi(world, "play", Number.isFinite(idx) ? Math.max(0, idx) : 0);
    },
    card_select: (world: World, args: readonly string[]) => {
      const idx = Number.parseInt(args[0] ?? "0", 10);
      sendCardUi(world, "select", Number.isFinite(idx) ? Math.max(0, idx) : 0);
    },
    card_end_turn: (world: World) => sendCardUi(world, "end-turn", 0),
    card_target: (world: World, args: readonly string[]) => {
      const idx = Number.parseInt(args[0] ?? "0", 10);
      sendCardUi(world, "target", Number.isFinite(idx) ? Math.max(0, idx) : 0);
    },
    card_pick: (world: World, args: readonly string[]) => {
      if (args[0] === "skip") sendCardUi(world, "skip-reward", 0);
      else {
        const idx = Number.parseInt(args[0] ?? "0", 10);
        sendCardUi(world, "pick-reward", Number.isFinite(idx) ? Math.max(0, idx) : 0);
      }
    },
    card_campfire: (world: World, args: readonly string[]) => {
      if (args[0] === "skip") sendCardUi(world, "skip-campfire", 0);
      else {
        const idx = Number.parseInt(args[0] ?? "0", 10);
        sendCardUi(world, "pick-campfire", Number.isFinite(idx) ? Math.max(0, idx) : 0);
      }
    },
  },
  facts(world: World) {
    const r = must(world.resource(Run)) as unknown as RunState;
    const hero = world.find("kit-hero")!;
    const heroHp = must(world.get(hero, og.Health));
    const spec = activeEncounterSpec(r.encounter);
    const e0 = enemyEntityAt(world, r.encounter, 0);
    const e1 = enemyEntityAt(world, r.encounter, 1);
    const hp0 = e0 ? must(world.get(e0, og.Health)) : null;
    const hp1 = e1 ? must(world.get(e1, og.Health)) : null;
    const enemy0Hp = hp0 ? Math.max(0, Math.round(hp0.value)) : 0;
    const enemy1Hp = spec.enemies.length > 1 && hp1 ? Math.max(0, Math.round(hp1.value)) : 0;
    const enemyHp = enemy0Hp + enemy1Hp;
    const enemyPoison =
      (e0 ? statusStacks(world, e0, "poison") : 0) +
      (spec.enemies.length > 1 && e1 ? statusStacks(world, e1, "poison") : 0);
    const enemyWeak =
      (e0 ? statusStacks(world, e0, "weak") : 0) +
      (spec.enemies.length > 1 && e1 ? statusStacks(world, e1, "weak") : 0);
    return {
      encounter: r.encounter + 1,
      turn: r.turn,
      phase: r.phase,
      beatKind: r.beatKind,
      energy: r.energy,
      maxEnergy: r.maxEnergy,
      heroHp: Math.max(0, Math.round(heroHp.value)),
      heroBlock: r.heroBlock,
      heroFury: statusStacks(world, hero, "fury"),
      heroStrength: effectiveHeroStrength(world, r),
      relicKind: r.relicKind,
      enemyCount: spec.enemies.length,
      enemiesAlive: livingEnemySlots(world, r.encounter).length,
      enemyHp,
      enemy0Hp,
      enemy1Hp,
      enemyBlock: r.enemyBlock0 + r.enemyBlock1,
      enemyPoison,
      enemyWeak,
      targetEnemy: r.targetEnemy,
      selectedSlot: r.selectedSlot,
      handCount: r.hand.length,
      drawCount: r.drawPile.length,
      discardCount: r.discardPile.length,
      exhaustCount: r.exhaustPile.length,
      exhaustedTotal: r.exhaustedTotal,
      aoePlays: r.aoePlays,
      deckCount: r.deck.length,
      hand0: r.hand.length > 0 ? r.hand[0]! : NONE_SLOT,
      cardsPlayed: r.cardsPlayed,
      statusTicks: r.statusTicks,
      rewardsDrafted: r.rewardsDrafted,
      campfiresDone: r.campfiresDone,
      rewardOfferCount: r.rewardOffers.length,
      ended: r.ended,
    };
  },
};
