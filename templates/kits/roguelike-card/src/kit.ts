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
  type World,
} from "@origingame/engine";
import type { DamageHit } from "@origingame/engine/ui/components/hud/damage-numbers.tsx";
import { must, sound } from "./kit-support.ts";
import { KitFraming } from "./kit-framing.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { CardRow } from "./schema/cards.ts";
import {
  cardHud,
  type CardRewardOfferView,
  type CardSlotView,
  type StatusBadgeView,
} from "./hud-state.ts";

export { CardRow } from "./schema/cards.ts";

const CARDS_TABLE = "base/kit/tables/cards";
const IS_2D = kitForm === "2d";
const BASE_ENERGY = 3;
const DRAW_PER_TURN = 5;
const MAX_HAND = 7;
const NONE_SLOT = 99;
const POISON_PERIOD_TICKS = 45;
const POISON_DURATION_TICKS = 140;

interface EnemyIntentSpec {
  readonly kind: "attack" | "defend" | "venom" | "buff";
  readonly value: number;
  readonly statusStacks?: number;
}

interface EncounterSpec {
  readonly entityName: string;
  readonly nameKey: string;
  readonly maxHp: number;
  readonly intents: readonly EnemyIntentSpec[];
}

const ENCOUNTERS: readonly EncounterSpec[] = [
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
  {
    entityName: "enemy-1",
    nameKey: "kit.card.enemy.alchemist",
    maxHp: 30,
    intents: [
      { kind: "venom", value: 5, statusStacks: 1 },
      { kind: "defend", value: 7 },
      { kind: "attack", value: 10 },
    ],
  },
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
];

const HERO_BASE = IS_2D ? { x: -2.6, y: 0.85, z: 0 } : { x: -2.35, y: 0.4, z: 0 };
const ENEMY_BASE = IS_2D ? { x: 2.6, y: 0.85, z: 0 } : { x: 2.35, y: 0.4, z: 0 };
const PARKED_POS = IS_2D ? { x: 0, y: -80, z: 0 } : { x: 0, y: -30, z: -100 };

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
  phase: u32(0), // 0 = combat, 1 = reward draft, 2 = ended
  energy: u32(BASE_ENERGY),
  maxEnergy: u32(BASE_ENERGY),
  heroBlock: u32(0),
  enemyBlock: u32(0),
  intentStep: u32(0),
  selectedSlot: u32(NONE_SLOT),
  cardsPlayed: u32(0),
  totalTurns: u32(1),
  statusTicks: u32(0),
  rewardsDrafted: u32(0),
  heroLunge: f32(0),
  enemyLunge: f32(0),
  ended: u32(0), // 0 = running, 1 = victory, 2 = defeat
  hitSeq: u32(0),
  deck: list(u32(), 32),
  drawPile: list(u32(), 32),
  hand: list(u32(), 8),
  discardPile: list(u32(), 32),
  rewardOffers: list(u32(), 3),
});

interface RunState {
  encounter: number;
  turn: number;
  phase: number;
  energy: number;
  maxEnergy: number;
  heroBlock: number;
  enemyBlock: number;
  intentStep: number;
  selectedSlot: number;
  cardsPlayed: number;
  totalTurns: number;
  statusTicks: number;
  rewardsDrafted: number;
  heroLunge: number;
  enemyLunge: number;
  ended: number;
  hitSeq: number;
  deck: readonly number[];
  drawPile: readonly number[];
  hand: readonly number[];
  discardPile: readonly number[];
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
  readonly starterCount: number;
  readonly rewardPool: number;
}

function loadCardCatalog(world: World): CardData[] {
  const rows = must(og.table.rows(world, CARDS_TABLE));
  return rows.map((row, rowIndex) => {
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
      starterCount: info.starterCount,
      rewardPool: info.rewardPool,
    };
  });
}

function activeEnemySpec(encounter: number): EncounterSpec {
  return ENCOUNTERS[Math.min(encounter, ENCOUNTERS.length - 1)]!;
}

function activeEnemyEntity(world: World, encounter: number): Entity {
  return world.find(activeEnemySpec(encounter).entityName)!;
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
  for (const s of entities.value.statuses) {
    if (!world.alive(s)) continue;
    const p = world.get(s, og.Parent);
    const st = world.get(s, og.Status);
    if (p.ok && p.value.entity === target && st.ok && st.value.kind === kind) {
      const next = st.value.stacks - amount;
      if (next <= 0) must(world.despawn(s));
      else must(world.set(s, og.Status, { stacks: next }));
    }
  }
}

function applyStatus(world: World, target: Entity, kind: string, stacks: number) {
  if (stacks <= 0) return;
  const status = must(world.spawn({ parent: target, bare: true }));
  const isPoison = kind === "poison";
  must(
    world.insert(status, og.Status, {
      kind,
      stacking: "stack",
      ticks: isPoison ? POISON_DURATION_TICKS : 0,
      stacks,
      maxStacks: 20,
      periodTicks: isPoison ? POISON_PERIOD_TICKS : 0,
    }),
  );
  og.assert.reachable(`status ${kind} applied`);
}

function flashEntity(world: World, entity: Entity, color: { r: number; g: number; b: number }) {
  og.tween.flash(world, { entity, color, amount: 0.9, duration: 0.16 });
}

function pushHit(
  r: RunState,
  hits: DamageHit[],
  pos: { x: number; y: number; z: number },
  amount: number,
  kind: string,
) {
  if (amount <= 0) return;
  r.hitSeq++;
  const yOffset = IS_2D ? 0.95 : 1.55;
  hits.push({
    id: `hit-${r.hitSeq}`,
    entity: 0,
    at: `${pos.x.toFixed(2)} ${(pos.y + yOffset).toFixed(2)} ${pos.z.toFixed(2)}`,
    amount: Math.round(amount),
    kind,
  });
}

function showEncounterEnemy(world: World, encounter: number) {
  for (let i = 0; i < ENCOUNTERS.length; i++) {
    const spec = ENCOUNTERS[i]!;
    const ent = world.find(spec.entityName);
    if (ent === null) continue;
    if (i === encounter) {
      must(
        world.set(ent, og.Transform, {
          position: ENEMY_BASE,
          scale: { x: 1, y: 1, z: 1 },
        }),
      );
      must(world.set(ent, og.Health, { value: spec.maxHp, max: spec.maxHp, dead: false }));
    } else {
      must(
        world.set(ent, og.Transform, {
          position: PARKED_POS,
          scale: { x: 0.0001, y: 0.0001, z: 0.0001 },
        }),
      );
    }
  }
}

function beginEncounter(world: World, r: RunState, encounter: number) {
  const hero = world.find("kit-hero")!;
  clearStatuses(world, hero);
  for (const spec of ENCOUNTERS) {
    const ent = world.find(spec.entityName);
    if (ent !== null) clearStatuses(world, ent);
  }
  r.encounter = encounter;
  r.turn = 1;
  r.phase = 0;
  r.energy = BASE_ENERGY;
  r.maxEnergy = BASE_ENERGY;
  r.heroBlock = 0;
  r.enemyBlock = 0;
  r.intentStep = 0;
  r.selectedSlot = NONE_SLOT;
  r.rewardOffers = [];
  r.hand = [];
  r.discardPile = [];
  r.drawPile = shuffleNumbers(world, r.deck);
  showEncounterEnemy(world, encounter);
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
  hits: DamageHit[],
  pos: { x: number; y: number; z: number },
  hitColor: { r: number; g: number; b: number },
): { remainingBlock: number; hpDamage: number } {
  const absorbed = Math.min(currentBlock, rawDamage);
  const remainingBlock = currentBlock - absorbed;
  const hpDamage = rawDamage - absorbed;
  if (hpDamage > 0) {
    og.combat.damage(world, { target, amount: hpDamage, source, bypassInvulnerability: true });
    flashEntity(world, target, hitColor);
    pushHit(r, hits, pos, hpDamage, hpDamage >= 10 ? "crit" : "");
  } else if (absorbed > 0) {
    flashEntity(world, target, { r: 0.45, g: 0.78, b: 1.0 });
  }
  return { remainingBlock, hpDamage };
}

function checkEncounterOutcome(
  world: World,
  r: RunState,
  hero: Entity,
  enemy: Entity,
  catalog: readonly CardData[],
) {
  if (r.ended > 0 || r.phase !== 0) return;
  const enemyHp = must(world.get(enemy, og.Health));
  if (enemyHp.value <= 0 || enemyHp.dead) {
    clearStatuses(world, enemy);
    clearStatuses(world, hero);
    sound(world);
    og.camera.punch(world, 0.14);
    og.assert.reachable("encounter cleared");
    if (r.encounter + 1 >= ENCOUNTERS.length) {
      r.phase = 2;
      r.ended = 1;
      const heroHp = must(world.get(hero, og.Health));
      og.assert.reachable("run victory");
      finishKitRun(world, {
        won: true,
        title: "kit.card.victory",
        grade: heroHp.value >= 28 ? "S" : heroHp.value >= 16 ? "A" : "B",
        score: (r.encounter + 1) * 300 + Math.round(heroHp.value) * 10 + r.rewardsDrafted * 50,
        best: (r.encounter + 1) * 300 + Math.round(heroHp.value) * 10 + r.rewardsDrafted * 50,
        stats: [
          { id: "encounters", name: "kit.card.stat.encounters", value: ENCOUNTERS.length, best: true },
          { id: "cards", name: "kit.card.stat.cardsPlayed", value: r.cardsPlayed, best: false },
          { id: "turns", name: "kit.card.stat.turns", value: r.totalTurns, best: false },
          { id: "deck", name: "kit.card.stat.deckSize", value: r.deck.length, best: false },
        ],
      });
    } else {
      r.phase = 1;
      r.selectedSlot = NONE_SLOT;
      r.rewardOffers = rollRewardOffers(world, catalog);
      og.assert.reachable("reward draft opened");
    }
    return;
  }

  const heroHp = must(world.get(hero, og.Health));
  if (heroHp.value <= 0 || heroHp.dead) {
    clearStatuses(world, enemy);
    clearStatuses(world, hero);
    r.phase = 2;
    r.ended = 2;
    og.assert.reachable("run defeat");
    finishKitRun(world, {
      won: false,
      title: "kit.card.defeat",
      grade: "",
      score: r.encounter * 300 + r.cardsPlayed * 10,
      best: r.encounter * 300 + r.cardsPlayed * 10,
      stats: [
        { id: "encounters", name: "kit.card.stat.encounters", value: r.encounter, best: false },
        { id: "cards", name: "kit.card.stat.cardsPlayed", value: r.cardsPlayed, best: false },
      ],
    });
  }
}

function playCardAt(
  world: World,
  r: RunState,
  handIndex: number,
  catalog: readonly CardData[],
  hits: DamageHit[],
): boolean {
  if (r.phase !== 0 || r.ended > 0) return false;
  if (handIndex < 0 || handIndex >= r.hand.length) return false;
  const rowIndex = r.hand[handIndex]!;
  const card = catalog[rowIndex];
  if (!card || r.energy < card.cost) return false;

  const hero = world.find("kit-hero")!;
  const enemy = activeEnemyEntity(world, r.encounter);
  const fury = statusStacks(world, hero, "fury");

  r.energy -= card.cost;
  r.cardsPlayed++;
  r.selectedSlot = NONE_SLOT;

  const nextHand = [...r.hand];
  nextHand.splice(handIndex, 1);
  r.hand = nextHand;
  r.discardPile = [...r.discardPile, rowIndex];

  sound(world);
  og.assert.reachable("card played");

  if (card.damage > 0) {
    const totalDamage = card.damage + fury;
    r.heroLunge = 1.0;
    og.camera.punch(world, totalDamage >= 10 ? 0.11 : 0.06);
    og.camera.shake(world, totalDamage >= 10 ? 0.22 : 0.12);
    const result = dealBlockedDamage(
      world,
      enemy,
      hero,
      totalDamage,
      r.enemyBlock,
      r,
      hits,
      ENEMY_BASE,
      { r: 1.0, g: 0.92, b: 0.85 },
    );
    r.enemyBlock = result.remainingBlock;
    og.assert.reachable("attack card played");
  }

  if (card.block > 0) {
    r.heroBlock += card.block;
    flashEntity(world, hero, { r: 0.35, g: 0.72, b: 1.0 });
    og.camera.punch(world, 0.04);
    og.assert.reachable("block card played");
  }

  if (card.heal > 0) {
    og.combat.heal(world, { target: hero, amount: card.heal });
    flashEntity(world, hero, { r: 0.3, g: 0.95, b: 0.55 });
    pushHit(r, hits, HERO_BASE, card.heal, "heal");
    og.assert.reachable("heal card played");
  }

  if (card.energyGain > 0) {
    r.energy += card.energyGain;
    flashEntity(world, hero, { r: 1.0, g: 0.85, b: 0.25 });
    og.assert.reachable("energy card played");
  }

  if (card.statusKind && card.statusStacks > 0) {
    if (card.statusKind === "fury") {
      applyStatus(world, hero, "fury", card.statusStacks);
      flashEntity(world, hero, { r: 1.0, g: 0.55, b: 0.15 });
    } else {
      applyStatus(world, enemy, card.statusKind, card.statusStacks);
      if (card.statusKind === "poison") {
        flashEntity(world, enemy, { r: 0.32, g: 0.96, b: 0.38 });
      }
    }
  }

  if (card.draw > 0) {
    drawCards(world, r, card.draw);
    og.assert.reachable("draw card played");
  }

  checkEncounterOutcome(world, r, hero, enemy, catalog);
  return true;
}

function endPlayerTurn(world: World, r: RunState, catalog: readonly CardData[], hits: DamageHit[]) {
  if (r.phase !== 0 || r.ended > 0) return;
  const hero = world.find("kit-hero")!;
  const enemy = activeEnemyEntity(world, r.encounter);
  const spec = activeEnemySpec(r.encounter);
  const intent = spec.intents[r.intentStep % spec.intents.length]!;

  // Discard remaining hand.
  if (r.hand.length > 0) {
    r.discardPile = [...r.discardPile, ...r.hand];
    r.hand = [];
  }
  r.selectedSlot = NONE_SLOT;
  r.enemyBlock = 0;

  // Resolve telegraphed enemy intent.
  const weak = statusStacks(world, enemy, "weak");
  const enemyFury = statusStacks(world, enemy, "fury");
  if (intent.kind === "attack" || intent.kind === "venom") {
    const base = intent.value + enemyFury;
    const dmg = weak > 0 ? Math.max(1, Math.floor(base * 0.75)) : base;
    r.enemyLunge = 1.0;
    og.camera.shake(world, 0.2);
    const res = dealBlockedDamage(
      world,
      hero,
      enemy,
      dmg,
      r.heroBlock,
      r,
      hits,
      HERO_BASE,
      { r: 1.0, g: 0.28, b: 0.25 },
    );
    r.heroBlock = res.remainingBlock;
    if (intent.kind === "venom" && intent.statusStacks) {
      applyStatus(world, hero, "poison", intent.statusStacks);
    }
  } else if (intent.kind === "defend") {
    r.enemyBlock += intent.value;
    flashEntity(world, enemy, { r: 0.55, g: 0.76, b: 1.0 });
  } else if (intent.kind === "buff") {
    r.enemyBlock += intent.value;
    if (intent.statusStacks) applyStatus(world, enemy, "fury", intent.statusStacks);
    flashEntity(world, enemy, { r: 1.0, g: 0.6, b: 0.2 });
  }

  sound(world);
  decrementStatus(world, enemy, "weak", 1);
  og.assert.reachable("turn ended");

  checkEncounterOutcome(world, r, hero, enemy, catalog);
  if (r.phase !== 0 || r.ended > 0) return;

  // Begin next player turn.
  r.intentStep++;
  r.turn++;
  r.totalTurns++;
  r.energy = r.maxEnergy;
  r.heroBlock = 0;
  drawCards(world, r, DRAW_PER_TURN);
}

function pickReward(world: World, r: RunState, offerIndex: number) {
  if (r.phase !== 1 || r.ended > 0) return;
  if (offerIndex >= 0 && offerIndex < r.rewardOffers.length) {
    const cardRowIndex = r.rewardOffers[offerIndex]!;
    r.deck = [...r.deck, cardRowIndex];
    r.rewardsDrafted++;
    sound(world);
    og.assert.reachable("reward card drafted");
  } else {
    sound(world);
    og.assert.reachable("reward skipped");
  }
  beginEncounter(world, r, r.encounter + 1);
}

function buildStatusBadges(world: World, target: Entity): StatusBadgeView[] {
  const out: StatusBadgeView[] = [];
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

function syncHud(world: World, r: RunState, catalog: readonly CardData[], hits: DamageHit[]) {
  const hero = world.find("kit-hero")!;
  const enemy = activeEnemyEntity(world, r.encounter);
  const spec = activeEnemySpec(r.encounter);
  const intent = spec.intents[r.intentStep % spec.intents.length]!;
  const enemyWeak = statusStacks(world, enemy, "weak");
  const enemyFury = statusStacks(world, enemy, "fury");
  const intentValue =
    intent.kind === "attack" || intent.kind === "venom"
      ? enemyWeak > 0
        ? Math.max(1, Math.floor((intent.value + enemyFury) * 0.75))
        : intent.value + enemyFury
      : intent.value;

  const intentIcon =
    intent.kind === "attack"
      ? "sword"
      : intent.kind === "venom"
        ? "potion"
        : intent.kind === "buff"
          ? "fire"
          : "shield";

  const heroHp = must(world.get(hero, og.Health));
  const enemyHp = must(world.get(enemy, og.Health));

  const handViews: CardSlotView[] = r.hand.map((rowIndex, handIndex) => {
    const c = catalog[rowIndex]!;
    return {
      id: `hand-${handIndex}-${c.id}`,
      handIndex,
      keyHint: `${handIndex + 1}`,
      nameKey: c.nameKey,
      textKey: c.textKey,
      icon: c.icon,
      type: c.cardType,
      typeKey: `kit.card.type.${c.cardType}`,
      rarity: c.rarity,
      cost: c.cost,
      playable: r.phase === 0 && r.energy >= c.cost,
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
      icon: c.icon,
      type: c.cardType,
      typeKey: `kit.card.type.${c.cardType}`,
      rarity: c.rarity,
      cost: c.cost,
    };
  });

  const selectedCard =
    r.selectedSlot < handViews.length ? handViews[r.selectedSlot]!.id : "";

  must(
    cardHud(world).update((prev) => ({
      encounter: r.encounter + 1,
      encounterCount: ENCOUNTERS.length,
      turn: r.turn,
      phase: r.phase === 0 ? "combat" : r.phase === 1 ? "reward" : "ended",
      heroHp: Math.max(0, Math.round(heroHp.value)),
      heroMaxHp: Math.max(1, Math.round(heroHp.max)),
      heroBlock: r.heroBlock,
      heroStatuses: buildStatusBadges(world, hero),
      enemyNameKey: spec.nameKey,
      enemyHp: Math.max(0, Math.round(enemyHp.value)),
      enemyMaxHp: Math.max(1, Math.round(enemyHp.max)),
      enemyBlock: r.enemyBlock,
      enemyStatuses: buildStatusBadges(world, enemy),
      intentKind: intent.kind,
      intentKey: `kit.card.intent.${intent.kind}`,
      intentValue,
      intentIcon,
      energy: r.energy,
      maxEnergy: r.maxEnergy,
      drawCount: r.drawPile.length,
      discardCount: r.discardPile.length,
      deckCount: r.deck.length,
      selectedCard,
      hand: handViews,
      rewardOffers: rewardViews,
      hits: hits.length ? [...prev.hits.slice(-4), ...hits] : prev.hits.slice(-4),
    })),
  );
}

const CardBattle = defineSystem(
  "KitCardBattle",
  {
    state: "session",
    value: "playing",
    reads: [og.Input, CardUiEvent, og.StatusTicked, og.AbilityEntities],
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
    ],
  },
  (_q, time, world) => {
    const r = must(world.resource(Run)) as unknown as RunState;
    const catalog = loadCardCatalog(world);
    const hero = world.find("kit-hero")!;
    const enemy = activeEnemyEntity(world, r.encounter);
    const hits: DamageHit[] = [];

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
    if (r.enemyLunge > 0) {
      r.enemyLunge = Math.max(0, r.enemyLunge - time.scaledDt * 4.5);
      const offset = math.sin(r.enemyLunge * Math.PI) * 1.15;
      must(
        world.set(enemy, og.Transform, {
          position: { x: ENEMY_BASE.x - offset, y: ENEMY_BASE.y, z: ENEMY_BASE.z },
        }),
      );
    }

    if (r.ended > 0) {
      syncHud(world, r, catalog, hits);
      return;
    }

    // Periodic og.StatusTicked handling (Poison DoT on enemy or hero).
    for (const tick of world.events(og.StatusTicked)) {
      if (r.phase !== 0 || tick.kind !== "poison") continue;
      if (tick.target === enemy || tick.target === hero) {
        const dmg = Math.max(1, tick.stacks);
        og.combat.damage(world, {
          target: tick.target,
          amount: dmg,
          source: tick.target === enemy ? hero : enemy,
          bypassInvulnerability: true,
        });
        flashEntity(world, tick.target, { r: 0.3, g: 0.96, b: 0.36 });
        pushHit(r, hits, tick.target === enemy ? ENEMY_BASE : HERO_BASE, dmg, "burn");
        r.statusTicks++;
        og.assert.reachable("status ticked");
        checkEncounterOutcome(world, r, hero, enemy, catalog);
      }
    }

    // UI button / command events.
    for (const ev of world.events(CardUiEvent)) {
      if (ev.action === "play") {
        playCardAt(world, r, ev.index, catalog, hits);
      } else if (ev.action === "select") {
        if (r.selectedSlot === ev.index) {
          playCardAt(world, r, ev.index, catalog, hits);
        } else {
          r.selectedSlot = ev.index;
        }
      } else if (ev.action === "end-turn") {
        endPlayerTurn(world, r, catalog, hits);
      } else if (ev.action === "pick-reward") {
        pickReward(world, r, ev.index);
      } else if (ev.action === "skip-reward") {
        pickReward(world, r, -1);
      }
    }

    // Keyboard shortcuts: 1-5 play cards (or 1-3 draft rewards), E/Space end turn (or skip reward).
    for (let slot = 0; slot < 5; slot++) {
      if (og.input.isActionJustPressed(world, `kit.card${slot + 1}`)) {
        if (r.phase === 0) {
          playCardAt(world, r, slot, catalog, hits);
        } else if (r.phase === 1 && slot < 3) {
          pickReward(world, r, slot);
        }
      }
    }
    if (og.input.isActionJustPressed(world, "kit.endTurn")) {
      if (r.phase === 0) {
        endPlayerTurn(world, r, catalog, hits);
      } else if (r.phase === 1) {
        pickReward(world, r, -1);
      }
    }

    syncHud(world, r, catalog, hits);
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
    // third-person-3d: dramatic angled tabletop duel view across the hero toward the enemy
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
    for (let i = 1; i <= 5; i++) {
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
        name: "kit.endTurn",
        label: "End Turn",
        bindings: [{ control: "KeyE" }, { control: "Space" }, { control: "pad.y" }],
      }),
    );

    must(og.table.load(world, CARDS_TABLE, CardRow));
    const catalog = loadCardCatalog(world);
    const starterDeck: number[] = [];
    for (const card of catalog) {
      for (let i = 0; i < card.starterCount; i++) {
        starterDeck.push(card.rowIndex);
      }
    }

    const r = must(world.resource(Run)) as unknown as RunState;
    r.deck = starterDeck;
    r.cardsPlayed = 0;
    r.totalTurns = 1;
    r.statusTicks = 0;
    r.rewardsDrafted = 0;
    r.ended = 0;
    r.hitSeq = 0;
    cardHud(world);
    beginEncounter(world, r, 0);
    syncHud(world, r, catalog, []);
  },
  commands: {
    card_play: (world: World, args: readonly string[]) => {
      const idx = Number.parseInt(args[0] ?? "0", 10);
      sendCardUi(world, "play", Number.isFinite(idx) ? Math.max(0, idx) : 0);
    },
    card_end_turn: (world: World) => sendCardUi(world, "end-turn", 0),
    card_pick: (world: World, args: readonly string[]) => {
      if (args[0] === "skip") sendCardUi(world, "skip-reward", 0);
      else {
        const idx = Number.parseInt(args[0] ?? "0", 10);
        sendCardUi(world, "pick-reward", Number.isFinite(idx) ? Math.max(0, idx) : 0);
      }
    },
  },
  facts(world: World) {
    const r = must(world.resource(Run)) as unknown as RunState;
    const hero = world.find("kit-hero")!;
    const enemy = activeEnemyEntity(world, r.encounter);
    const heroHp = must(world.get(hero, og.Health));
    const enemyHp = must(world.get(enemy, og.Health));
    return {
      encounter: r.encounter + 1,
      turn: r.turn,
      phase: r.phase,
      energy: r.energy,
      heroHp: Math.round(heroHp.value),
      heroBlock: r.heroBlock,
      heroFury: statusStacks(world, hero, "fury"),
      enemyHp: Math.round(enemyHp.value),
      enemyBlock: r.enemyBlock,
      enemyPoison: statusStacks(world, enemy, "poison"),
      enemyWeak: statusStacks(world, enemy, "weak"),
      handCount: r.hand.length,
      drawCount: r.drawPile.length,
      discardCount: r.discardPile.length,
      deckCount: r.deck.length,
      hand0: r.hand.length > 0 ? r.hand[0]! : NONE_SLOT,
      cardsPlayed: r.cardsPlayed,
      statusTicks: r.statusTicks,
      rewardsDrafted: r.rewardsDrafted,
      rewardOfferCount: r.rewardOffers.length,
      ended: r.ended,
    };
  },
};
