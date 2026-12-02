import { og, math, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import {
  loadStoreJson,
  must,
  playSfx,
  pollStoreJson,
  position,
  pushDamageNumber,
  saveStoreJson,
  spawnVfx,
  stepDamageNumbers,
  type FloatingNumber,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { KitFraming } from "./kit-framing.ts";
import { ShellAction, sendShell } from "./shell-state.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { GeneratorRow, UpgradeRow } from "./schema/economy.ts";
import {
  IdleUiEvent,
  idleHud,
  sendIdleUi,
  type BuyAmountMode,
  type IdleGeneratorItem,
  type IdleUpgradeItem,
  type WorkshopTab,
} from "./hud-state.ts";

export { GeneratorRow, UpgradeRow } from "./schema/economy.ts";
export { sendIdleUi } from "./hud-state.ts";

const IS_2D = kitForm === "2d";
const MILESTONE_GOAL = 200;
const OVERDRIVE_TICKS = 180;
const OVERDRIVE_PERIOD_TICKS = 30;
const BASE_CLICK_POWER = 2;
const STARDUST_BONUS = 0.25; // +25% multiplicative production & click power per Stardust
const OFFLINE_EFFICIENCY = 0.5;
const MIN_OFFLINE_SEC = 10;
const MAX_OFFLINE_SEC = 8 * 3600;
const SAVE_KEY = "kit.idle.save";
const MAX_BULK_COUNT = 100;
const CLICK_DRAG_LIMIT_SQ = 12 * 12;

const GENERATOR_IDS = ["windmill", "extractor", "conduit"] as const;
const UPGRADE_IDS = ["reinforced-hammer", "gear-tuning", "aether-prism", "wind-linkage"] as const;

type GeneratorId = (typeof GENERATOR_IDS)[number];
type UpgradeId = (typeof UPGRADE_IDS)[number];

const GENERATOR_DESC_KEYS: Readonly<Record<GeneratorId, string>> = {
  windmill: "kit.idle.gen.windmillDesc",
  extractor: "kit.idle.gen.extractorDesc",
  conduit: "kit.idle.gen.conduitDesc",
};

const GENERATOR_CYCLE_SEC: Readonly<Record<GeneratorId, number>> = {
  windmill: 1.0,
  extractor: 1.6,
  conduit: 2.4,
};

interface CachedGenerator {
  readonly id: GeneratorId;
  readonly nameKey: string;
  readonly icon: string;
  readonly slotPrefix: string;
  readonly baseCost: number;
  readonly costGrowth: number;
  readonly baseRate: number;
  readonly maxSlots: number;
}

interface CachedUpgrade {
  readonly id: UpgradeId;
  readonly nameKey: string;
  readonly descKey: string;
  readonly icon: string;
  readonly baseCost: number;
  readonly costGrowth: number;
  readonly targetStat: string;
  readonly modOp: string;
  readonly modAmount: number;
  readonly maxLevel: number;
}

interface CachedTables {
  readonly generators: readonly CachedGenerator[];
  readonly upgrades: readonly CachedUpgrade[];
  readonly genById: Readonly<Record<GeneratorId, CachedGenerator>>;
  readonly upgById: Readonly<Record<UpgradeId, CachedUpgrade>>;
}

interface WorkshopSave {
  readonly coins?: number;
  readonly runCoins?: number;
  readonly totalCoins?: number;
  readonly windmills?: number;
  readonly extractors?: number;
  readonly conduits?: number;
  readonly upgHammer?: number;
  readonly upgGears?: number;
  readonly upgPrism?: number;
  readonly upgSynergy?: number;
  readonly stardust?: number;
  readonly prestigeCount?: number;
  readonly productionRate?: number;
  readonly savedAtMs?: number;
}

function getTables(world: World): CachedTables {
  const scope = og.ui.scope(world, "kit-tables");
  const store = scope.writable<CachedTables | null>("rows", null);
  const existing = scope.get(store);
  if (existing !== null) return existing;

  const generators: CachedGenerator[] = [];
  const genMap = {} as Record<GeneratorId, CachedGenerator>;
  for (const id of GENERATOR_IDS) {
    const row = must(og.table.get(world, must(og.table.row(world, "base/kit/tables/generators", id)), GeneratorRow));
    const entry: CachedGenerator = {
      id,
      nameKey: row.nameKey,
      icon: row.icon,
      slotPrefix: row.slotPrefix,
      baseCost: row.baseCost,
      costGrowth: row.costGrowth,
      baseRate: row.baseRate,
      maxSlots: row.maxSlots,
    };
    generators.push(entry);
    genMap[id] = entry;
  }

  const upgrades: CachedUpgrade[] = [];
  const upgMap = {} as Record<UpgradeId, CachedUpgrade>;
  for (const id of UPGRADE_IDS) {
    const row = must(og.table.get(world, must(og.table.row(world, "base/kit/tables/upgrades", id)), UpgradeRow));
    const entry: CachedUpgrade = {
      id,
      nameKey: row.nameKey,
      descKey: row.descKey,
      icon: row.icon,
      baseCost: row.baseCost,
      costGrowth: row.costGrowth,
      targetStat: row.targetStat,
      modOp: row.modOp,
      modAmount: row.modAmount,
      maxLevel: row.maxLevel,
    };
    upgrades.push(entry);
    upgMap[id] = entry;
  }

  const cached: CachedTables = { generators, upgrades, genById: genMap, upgById: upgMap };
  must(store.set(cached));
  return cached;
}

const Run = defineResource("WorkshopRun", {
  coins: f32(0),
  runCoins: f32(0),
  totalCoins: f32(0),
  productionRate: f32(0),
  clickPower: f32(BASE_CLICK_POWER),
  clicks: u32(0),
  worldClicks: u32(0),
  windmills: u32(0),
  extractors: u32(0),
  conduits: u32(0),
  upgHammer: u32(0),
  upgGears: u32(0),
  upgPrism: u32(0),
  upgSynergy: u32(0),
  overdrives: u32(0),
  overdriveTicks: u32(0),
  overdriveActive: u32(0),
  overdriveLeftTicks: u32(0),
  milestoneReached: u32(0),
  endless: u32(0),
  stardust: u32(0),
  prestigeCount: u32(0),
  prestigeConfirming: u32(0),
  tab: u32(0), // 0 = generators (build), 1 = upgrades, 2 = prestige, 3 = live (mobile)
  selectedGen: u32(0), // 0 = windmill, 1 = extractor, 2 = conduit
  buyAmountMode: u32(0), // 0 = "1", 1 = "10", 2 = "max"
  drawerOpen: u32(0),
  visibleSlots: u32(0),
  animTime: f32(0),
  forgePulse: f32(0),
  pointerDown: u32(0),
  pointerId: u32(0),
  pointerStartX: f32(0),
  pointerStartY: f32(0),
  offlineOpen: u32(0),
  offlineSeconds: u32(0),
  offlineCoins: f32(0),
  offlineClaims: u32(0),
  storeChecked: u32(0),
  storeReq: u32(0),
  saveDirty: u32(0),
  saveCooldown: u32(0),
});

function scaledCost(baseCost: number, growth: number, owned: number): number {
  let cost = baseCost;
  for (let i = 0; i < owned; i++) cost *= growth;
  return Math.round(cost);
}

function buyModeString(mode: number): BuyAmountMode {
  if (mode === 1) return "10";
  if (mode === 2) return "max";
  return "1";
}

function tabToString(tab: number): WorkshopTab {
  if (tab === 1) return "upgrades";
  if (tab === 2) return "prestige";
  if (tab === 3) return "live";
  return "generators";
}

function computeBulkPurchase(
  baseCost: number,
  growth: number,
  owned: number,
  maxLevel: number,
  coins: number,
  mode: BuyAmountMode,
): { readonly count: number; readonly cost: number; readonly affordable: boolean } {
  const remaining = maxLevel > 0 ? Math.max(0, maxLevel - owned) : MAX_BULK_COUNT;
  if (remaining <= 0) {
    return { count: 0, cost: 0, affordable: false };
  }
  if (mode === "1") {
    const cost = scaledCost(baseCost, growth, owned);
    return { count: 1, cost, affordable: coins >= cost };
  }
  if (mode === "10") {
    const target = Math.min(10, remaining);
    let total = 0;
    for (let i = 0; i < target; i++) total += scaledCost(baseCost, growth, owned + i);
    return { count: target, cost: total, affordable: target > 0 && coins >= total };
  }
  // mode === "max"
  let count = 0;
  let total = 0;
  while (count < remaining) {
    const next = scaledCost(baseCost, growth, owned + count);
    if (total + next > coins) break;
    total += next;
    count++;
  }
  if (count > 0) {
    return { count, cost: total, affordable: true };
  }
  return { count: 0, cost: scaledCost(baseCost, growth, owned), affordable: false };
}

function prestigeThreshold(prestigeCount: number): number {
  return Math.round(MILESTONE_GOAL * Math.pow(2.5, prestigeCount));
}

function computePrestigeGain(runCoins: number, prestigeCount: number): number {
  const req = prestigeThreshold(prestigeCount);
  if (runCoins < req) return 0;
  return Math.max(1, Math.floor(Math.sqrt(runCoins / (req / 4))));
}

function statValue(world: World, statEntity: Entity | null, fallback: number, allowZero = false): number {
  if (statEntity === null) return fallback;
  const s = world.get(statEntity, og.Stat);
  if (!s.ok) return fallback;
  if (allowZero) return s.value.value;
  return s.value.value > 0 ? s.value.value : s.value.base;
}

function getGenCount(r: { windmills: number; extractors: number; conduits: number }, id: GeneratorId): number {
  if (id === "windmill") return r.windmills;
  if (id === "extractor") return r.extractors;
  return r.conduits;
}

function setGenCount(r: { windmills: number; extractors: number; conduits: number }, id: GeneratorId, next: number) {
  if (id === "windmill") r.windmills = next;
  else if (id === "extractor") r.extractors = next;
  else r.conduits = next;
}

function getUpgLevel(
  r: { upgHammer: number; upgGears: number; upgPrism: number; upgSynergy: number },
  id: UpgradeId,
): number {
  if (id === "reinforced-hammer") return r.upgHammer;
  if (id === "gear-tuning") return r.upgGears;
  if (id === "aether-prism") return r.upgPrism;
  return r.upgSynergy;
}

function setUpgLevel(
  r: { upgHammer: number; upgGears: number; upgPrism: number; upgSynergy: number },
  id: UpgradeId,
  next: number,
) {
  if (id === "reinforced-hammer") r.upgHammer = next;
  else if (id === "gear-tuning") r.upgGears = next;
  else if (id === "aether-prism") r.upgPrism = next;
  else r.upgSynergy = next;
}

function syncDioramaSlot(world: World, slotName: string, active: boolean, tierBoost: number, pop = false) {
  const e = world.find(slotName);
  if (e === null) return null;
  if (!active) {
    must(world.set(e, og.Transform, { scale: { x: 0.0001, y: 0.0001, z: 0.0001 } }));
    return e;
  }
  const s = 1 + Math.min(0.24, tierBoost * 0.06);
  must(world.set(e, og.Transform, { scale: { x: s, y: s, z: s } }));
  if (pop) {
    og.tween.squash(world, {
      entity: e,
      impact: IS_2D ? { x: s * 1.24, y: s * 0.78, z: 1 } : { x: s * 1.22, y: s * 0.78, z: s * 1.22 },
      rest: { x: s, y: s, z: s },
      duration: 0.22,
      ease: "back.out",
    });
  }
  return e;
}

function syncAllDioramaSlots(
  world: World,
  r: { windmills: number; extractors: number; conduits: number; visibleSlots: number },
  tables: CachedTables,
) {
  for (const gen of tables.generators) {
    const owned = getGenCount(r, gen.id);
    const extraTier = Math.max(0, owned - gen.maxSlots);
    for (let i = 0; i < gen.maxSlots; i++) {
      const active = i < owned;
      const boost = i === gen.maxSlots - 1 ? extraTier : 0;
      syncDioramaSlot(world, `${gen.slotPrefix}-${i}`, active, boost, false);
    }
  }
  r.visibleSlots =
    Math.min(3, r.windmills) +
    Math.min(3, r.extractors) +
    Math.min(3, r.conduits);
}

function upsertModifier(
  world: World,
  forge: Entity,
  name: string,
  stat: Entity | null,
  op: "add" | "percent" | "multiply",
  amount: number,
) {
  if (stat === null) return;
  const existing = world.find(name);
  if (existing !== null) {
    must(world.set(existing, og.Modifier, { stat, op, amount }));
  } else if (amount !== 0) {
    const mod = must(world.spawn({ name, parent: forge, bare: true }));
    must(world.insert(mod, og.Modifier, { stat, op, amount }));
  }
}

function syncAllModifiers(
  world: World,
  forge: Entity,
  statProd: Entity | null,
  statClick: Entity | null,
  r: {
    windmills: number;
    extractors: number;
    conduits: number;
    upgHammer: number;
    upgGears: number;
    upgPrism: number;
    upgSynergy: number;
    stardust: number;
  },
  tables: CachedTables,
) {
  upsertModifier(world, forge, "forge/mod-gen-windmill", statProd, "add", r.windmills * tables.genById.windmill.baseRate);
  upsertModifier(world, forge, "forge/mod-gen-extractor", statProd, "add", r.extractors * tables.genById.extractor.baseRate);
  upsertModifier(world, forge, "forge/mod-gen-conduit", statProd, "add", r.conduits * tables.genById.conduit.baseRate);

  upsertModifier(world, forge, "forge/mod-upg-hammer", statClick, "add", r.upgHammer * tables.upgById["reinforced-hammer"].modAmount);
  upsertModifier(world, forge, "forge/mod-upg-gears", statProd, "percent", r.upgGears * tables.upgById["gear-tuning"].modAmount);

  const prismBase = tables.upgById["aether-prism"].modAmount;
  const prismMul = r.upgPrism > 0 ? Math.pow(1 + prismBase, r.upgPrism) - 1 : 0;
  upsertModifier(world, forge, "forge/mod-upg-prism", statProd, "multiply", prismMul);

  const synAmount =
    r.upgSynergy > 0 && r.windmills > 0 && r.extractors > 0
      ? r.upgSynergy * r.windmills * tables.upgById["wind-linkage"].modAmount
      : 0;
  upsertModifier(world, forge, "forge/mod-upg-synergy", statProd, "percent", synAmount);

  const prestigeAmount = r.stardust * STARDUST_BONUS;
  upsertModifier(world, forge, "forge/mod-prestige-prod", statProd, "multiply", prestigeAmount);
  upsertModifier(world, forge, "forge/mod-prestige-click", statClick, "multiply", prestigeAmount);
}

function hitForgeFromScreen(world: World, forge: Entity, screenX: number, screenY: number): boolean {
  const camera = must(world.resource(og.Camera));
  const ray = camera.screenToRay(screenX, screenY);
  const forgePos = position(world, forge);
  if (IS_2D) {
    if (Math.abs(ray.direction.z) < 0.0001) return false;
    const t = (forgePos.z - ray.origin.z) / ray.direction.z;
    if (t < 0) return false;
    const wx = ray.origin.x + ray.direction.x * t;
    const wy = ray.origin.y + ray.direction.y * t;
    const dx = wx - forgePos.x;
    const dy = wy - forgePos.y;
    return dx * dx + dy * dy <= 1.5 * 1.5;
  }
  // 2.5D / 3D ray-sphere intersection covering plinth, furnace waist, core & halo.
  const dl = math.sqrt(
    ray.direction.x * ray.direction.x +
    ray.direction.y * ray.direction.y +
    ray.direction.z * ray.direction.z,
  );
  if (dl < 0.0001) return false;
  const dx = ray.direction.x / dl;
  const dy = ray.direction.y / dl;
  const dz = ray.direction.z / dl;
  const cx = forgePos.x;
  const cy = forgePos.y + 1.35;
  const cz = forgePos.z;
  const ox = ray.origin.x - cx;
  const oy = ray.origin.y - cy;
  const oz = ray.origin.z - cz;
  const radius = 2.0;
  const b = ox * dx + oy * dy + oz * dz;
  const c = ox * ox + oy * oy + oz * oz - radius * radius;
  const disc = b * b - c;
  if (disc < 0) return false;
  const root = math.sqrt(disc);
  return -b - root >= 0 || -b + root >= 0;
}

function canUsePlatformStore(world: World): boolean {
  const info = og.platform.info(world);
  return info.host !== "none" && info.clock !== "none" && info.clock !== "fixed";
}

function saveWorkshopSnapshot(
  world: World,
  r: {
    coins: number;
    runCoins: number;
    totalCoins: number;
    windmills: number;
    extractors: number;
    conduits: number;
    upgHammer: number;
    upgGears: number;
    upgPrism: number;
    upgSynergy: number;
    stardust: number;
    prestigeCount: number;
    productionRate: number;
  },
) {
  if (!canUsePlatformStore(world)) return;
  const nowMs = og.platform.now(world);
  if (nowMs <= 0) return;
  saveStoreJson(world, SAVE_KEY, {
    coins: Math.floor(r.coins),
    runCoins: Math.floor(r.runCoins),
    totalCoins: Math.floor(r.totalCoins),
    windmills: r.windmills,
    extractors: r.extractors,
    conduits: r.conduits,
    upgHammer: r.upgHammer,
    upgGears: r.upgGears,
    upgPrism: r.upgPrism,
    upgSynergy: r.upgSynergy,
    stardust: r.stardust,
    prestigeCount: r.prestigeCount,
    productionRate: r.productionRate,
    savedAtMs: nowMs,
  });
}

function buyGenerator(
  world: World,
  forge: Entity,
  statProd: Entity | null,
  statClick: Entity | null,
  r: {
    coins: number;
    windmills: number;
    extractors: number;
    conduits: number;
    upgHammer: number;
    upgGears: number;
    upgPrism: number;
    upgSynergy: number;
    stardust: number;
    visibleSlots: number;
    forgePulse: number;
    saveDirty: number;
  },
  tables: CachedTables,
  id: GeneratorId,
  mode: BuyAmountMode,
): boolean {
  const row = tables.genById[id];
  const owned = getGenCount(r, id);
  const purchase = computeBulkPurchase(row.baseCost, row.costGrowth, owned, 0, r.coins, mode);
  if (!purchase.affordable || purchase.count <= 0) return false;
  r.coins -= purchase.cost;
  const next = owned + purchase.count;
  setGenCount(r, id, next);
  syncAllModifiers(world, forge, statProd, statClick, r, tables);

  const firstNewIdx = Math.min(owned, row.maxSlots - 1);
  const lastNewIdx = Math.min(next - 1, row.maxSlots - 1);
  let vfxSlot: Entity | null = null;
  for (let idx = firstNewIdx; idx <= lastNewIdx; idx++) {
    const extraTier = idx === row.maxSlots - 1 ? Math.max(0, next - row.maxSlots) : 0;
    vfxSlot = syncDioramaSlot(world, `${row.slotPrefix}-${idx}`, true, extraTier, true);
  }
  r.visibleSlots =
    Math.min(3, r.windmills) +
    Math.min(3, r.extractors) +
    Math.min(3, r.conduits);
  r.forgePulse = 1.0;
  r.saveDirty = 1;

  if (vfxSlot !== null) {
    const slotPos = position(world, vfxSlot);
    const fxPos = IS_2D
      ? { x: slotPos.x, y: slotPos.y, z: 0.25 }
      : { x: slotPos.x, y: slotPos.y + 1.1, z: slotPos.z };
    spawnVfx(world, "pickup-burst", fxPos, { scale: 0.9, tint: { r: 0.3, g: 0.88, b: 1.0 } });
  }
  playSfx(world, "build", { pitch: 1.0 + Math.min(0.4, next * 0.04) });
  og.assert.reachable("generator bought");
  og.assert.reachable(`generator ${id} bought`);
  if (purchase.count > 1) og.assert.reachable("bulk purchase");
  return true;
}

function buyUpgrade(
  world: World,
  forge: Entity,
  statProd: Entity | null,
  statClick: Entity | null,
  r: {
    coins: number;
    windmills: number;
    extractors: number;
    conduits: number;
    upgHammer: number;
    upgGears: number;
    upgPrism: number;
    upgSynergy: number;
    stardust: number;
    forgePulse: number;
    saveDirty: number;
  },
  tables: CachedTables,
  id: UpgradeId,
  mode: BuyAmountMode,
): boolean {
  const row = tables.upgById[id];
  if (id === "wind-linkage" && (r.windmills === 0 || r.extractors === 0)) return false;
  const level = getUpgLevel(r, id);
  if (level >= row.maxLevel) return false;
  const purchase = computeBulkPurchase(row.baseCost, row.costGrowth, level, row.maxLevel, r.coins, mode);
  if (!purchase.affordable || purchase.count <= 0) return false;
  r.coins -= purchase.cost;
  setUpgLevel(r, id, level + purchase.count);
  syncAllModifiers(world, forge, statProd, statClick, r, tables);
  r.forgePulse = 1.1;
  r.saveDirty = 1;

  const forgePos = position(world, forge);
  const fxPos = IS_2D
    ? { x: forgePos.x, y: forgePos.y, z: 0.25 }
    : { x: forgePos.x, y: forgePos.y + 1.8, z: forgePos.z };
  spawnVfx(world, "burst-ring", fxPos, { scale: 0.9, tint: { r: 0.72, g: 0.56, b: 1.0 } });
  playSfx(world, "upgrade", { pitch: 1.0 + level * 0.08 });
  og.assert.reachable("upgrade bought");
  og.assert.reachable(`upgrade ${id} bought`);
  return true;
}

const Play = defineSystem("KitWorkshop", {
  state: "session",
  value: "playing",
  after: ["og.abilities"],
  reads: [og.Input, og.Pointers, og.PointerDown, og.PointerUp, og.Camera, IdleUiEvent, og.AbilityUsed, og.StatusTicked],
  writes: [Run, ShellAction, og.Transform, og.Vfx, og.Stat, og.Modifier, og.Ability, og.AbilityUsed, og.Status, og.Parent],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const forge = world.find("forge");
  if (forge === null) return;

  const tables = getTables(world);
  const statProd = world.find("forge/stat-production");
  const statClick = world.find("forge/stat-click");
  const overdriveAbility = world.find("forge/ability-overdrive");
  const hudScope = og.ui.scope(world, "kit");
  const hudStore = idleHud(world);
  const hitsInternal = hudScope.writable<readonly FloatingNumber[]>("hits-internal", []);
  const prevHud = hudScope.get(hudStore);
  const prevInternalHits = hudScope.get(hitsInternal);
  let hits: FloatingNumber[] = stepDamageNumbers(prevInternalHits, 1);
  let hitsChanged = hits.length !== prevInternalHits.length;
  let hudDirty = prevHud.generators.length === 0 || hitsChanged;

  const forgePos = position(world, forge);
  const forgeVfxPos = IS_2D
    ? { x: forgePos.x, y: forgePos.y, z: 0.25 }
    : { x: forgePos.x, y: forgePos.y + 2.0, z: forgePos.z };

  const pushForgeFloat = (amount: number, color: string) => {
    const jitter = ((r.clicks + hits.length) % 5) - 2;
    const at = IS_2D
      ? { x: forgePos.x + jitter * 0.24, y: forgePos.y + 1.0, z: 0.15 }
      : { x: forgePos.x + jitter * 0.3, y: forgePos.y + 2.85, z: forgePos.z };
    hits = pushDamageNumber(hits, { amount: Math.max(1, Math.round(amount)), at, kind: "heal", color }, { tick: time.tick, max: 14 });
    hitsChanged = true;
    hudDirty = true;
  };

  // Optional live-session platform store load + offline earnings check (skipped under headless fixed/none clocks for 100% determinism).
  if (r.storeChecked === 0) {
    r.storeChecked = 1;
    if (canUsePlatformStore(world)) {
      r.storeReq = loadStoreJson(world, SAVE_KEY);
    }
  } else if (r.storeReq > 0) {
    const polled = pollStoreJson<WorkshopSave>(world, r.storeReq);
    if (polled.done) {
      r.storeReq = 0;
      const saved = polled.ok ? polled.value : null;
      if (saved && typeof saved === "object" && typeof saved.savedAtMs === "number" && saved.savedAtMs > 0) {
        r.coins = Math.max(0, Number(saved.coins) || 0);
        r.runCoins = Math.max(0, Number(saved.runCoins) || 0);
        r.totalCoins = Math.max(0, Number(saved.totalCoins) || 0);
        r.windmills = Math.max(0, Math.floor(Number(saved.windmills) || 0));
        r.extractors = Math.max(0, Math.floor(Number(saved.extractors) || 0));
        r.conduits = Math.max(0, Math.floor(Number(saved.conduits) || 0));
        r.upgHammer = Math.max(0, Math.floor(Number(saved.upgHammer) || 0));
        r.upgGears = Math.max(0, Math.floor(Number(saved.upgGears) || 0));
        r.upgPrism = Math.max(0, Math.floor(Number(saved.upgPrism) || 0));
        r.upgSynergy = Math.max(0, Math.floor(Number(saved.upgSynergy) || 0));
        r.stardust = Math.max(0, Math.floor(Number(saved.stardust) || 0));
        r.prestigeCount = Math.max(0, Math.floor(Number(saved.prestigeCount) || 0));
        if (r.totalCoins >= MILESTONE_GOAL || r.prestigeCount > 0) {
          r.milestoneReached = 1;
          r.endless = 1;
        }
        syncAllDioramaSlots(world, r, tables);
        syncAllModifiers(world, forge, statProd, statClick, r, tables);
        hudDirty = true;
        const nowMs = og.platform.now(world);
        const elapsedSec = Math.floor(Math.min(MAX_OFFLINE_SEC, Math.max(0, (nowMs - saved.savedAtMs) / 1000)));
        const savedRate = Math.max(0, Number(saved.productionRate) || 0);
        if (elapsedSec >= MIN_OFFLINE_SEC && savedRate > 0) {
          r.offlineOpen = 1;
          r.offlineSeconds = elapsedSec;
          r.offlineCoins = Math.max(1, Math.round(savedRate * elapsedSec * OFFLINE_EFFICIENCY));
        }
      }
    }
  }

  // Sync live engine-computed og.Stat values (base + all generator, upgrade, prestige & overdrive og.Modifiers).
  const prodRate = Math.max(0, statValue(world, statProd, 0, true));
  const clickPow = Math.max(1, statValue(world, statClick, BASE_CLICK_POWER, false));
  r.productionRate = prodRate;
  r.clickPower = clickPow;

  // Passive deterministic tick income driven by engine-computed Stat.value.
  if (prodRate > 0 && time.scaledDt > 0) {
    const earned = prodRate * time.scaledDt;
    r.coins += earned;
    r.runCoins += earned;
    r.totalCoins += earned;
  }

  // Track active Overdrive og.Status remaining duration.
  const activeStatus = world.find("forge/status-overdrive");
  if (activeStatus !== null) {
    const st = world.get(activeStatus, og.Status);
    r.overdriveActive = st.ok && st.value.ticks > 0 ? 1 : 0;
    r.overdriveLeftTicks = st.ok ? st.value.ticks : 0;
  } else {
    r.overdriveActive = 0;
    r.overdriveLeftTicks = 0;
  }

  const doHarvest = (fromWorldClick: boolean) => {
    r.coins += clickPow;
    r.runCoins += clickPow;
    r.totalCoins += clickPow;
    r.clicks++;
    if (fromWorldClick) r.worldClicks++;
    r.forgePulse = 1.0;
    og.tween.squash(world, {
      entity: forge,
      impact: IS_2D ? { x: 1.18, y: 0.84, z: 1 } : { x: 1.16, y: 0.82, z: 1.16 },
      rest: { x: 1, y: 1, z: 1 },
      duration: 0.16,
      ease: "back.out",
    });
    pushForgeFloat(clickPow, r.overdriveActive ? "#fde047" : "#fbbf24");
    playSfx(world, "coin", {
      combo: r.overdriveActive ? 5 : r.clicks % 4,
      pitch: r.overdriveActive ? 1.15 : 1.0,
    });
    spawnVfx(world, "pickup-burst", forgeVfxPos, {
      scale: r.overdriveActive ? 0.95 : 0.68,
      tint: { r: 1.0, g: 0.84, b: 0.25 },
    });
    og.assert.reachable("manual harvest");
    if (fromWorldClick) og.assert.reachable("world harvest");
  };

  // Direct world-clicking / tapping on the central Forge (short tap avoids OrbitCamera left-drag in 3D).
  for (const down of world.events(og.PointerDown)) {
    if (down.button === "left" && !r.offlineOpen) {
      r.pointerDown = 1;
      r.pointerId = down.id;
      r.pointerStartX = down.x;
      r.pointerStartY = down.y;
    }
  }
  for (const up of world.events(og.PointerUp)) {
    if (up.button === "left" && r.pointerDown && up.id === r.pointerId) {
      r.pointerDown = 0;
      const dx = up.x - r.pointerStartX;
      const dy = up.y - r.pointerStartY;
      if (dx * dx + dy * dy <= CLICK_DRAG_LIMIT_SQ && !r.offlineOpen && hitForgeFromScreen(world, forge, up.x, up.y)) {
        doHarvest(true);
      }
    }
  }

  const performPrestige = () => {
    const gain = computePrestigeGain(r.runCoins, r.prestigeCount);
    if (gain <= 0) return;
    r.stardust += gain;
    r.prestigeCount++;
    r.prestigeConfirming = 0;
    r.endless = 1;
    r.coins = 0;
    r.runCoins = 0;
    r.windmills = 0;
    r.extractors = 0;
    r.conduits = 0;
    r.upgHammer = 0;
    r.upgGears = 0;
    r.upgPrism = 0;
    r.upgSynergy = 0;
    r.tab = 0;
    r.forgePulse = 1.4;
    r.saveDirty = 1;

    const existingStatus = world.find("forge/status-overdrive");
    if (existingStatus !== null) must(world.despawn(existingStatus));
    r.overdriveActive = 0;
    r.overdriveLeftTicks = 0;

    syncAllDioramaSlots(world, r, tables);
    syncAllModifiers(world, forge, statProd, statClick, r, tables);

    og.camera.shake(world, 0.22);
    og.tween.squash(world, {
      entity: forge,
      impact: IS_2D ? { x: 1.28, y: 0.74, z: 1 } : { x: 1.25, y: 0.75, z: 1.25 },
      rest: { x: 1, y: 1, z: 1 },
      duration: 0.26,
      ease: "elastic.out",
    });
    spawnVfx(world, "burst-ring", forgeVfxPos, { scale: 2.0, tint: { r: 0.7, g: 0.46, b: 1.0 } });
    spawnVfx(world, "pickup-burst", forgeVfxPos, { scale: 1.4, tint: { r: 0.88, g: 0.72, b: 1.0 } });
    playSfx(world, "beacon", { pitch: 1.0, gain: 1.15 });
    pushForgeFloat(gain, "#c084fc");
    og.assert.reachable("prestige ascended");
  };

  const currentBuyMode = (): BuyAmountMode => buyModeString(r.buyAmountMode);

  // Process UI button clicks & deterministic playtest commands.
  for (const ev of world.events(IdleUiEvent)) {
    hudDirty = true;
    if (ev.action === "harvest") {
      doHarvest(false);
    } else if (ev.action === "buy-amount") {
      r.buyAmountMode = ev.value === "10" ? 1 : ev.value === "max" ? 2 : 0;
      playSfx(world, "ui");
    } else if (ev.action === "select-gen") {
      const idx = GENERATOR_IDS.indexOf(ev.value as GeneratorId);
      if (idx >= 0) {
        r.selectedGen = idx;
        if (!buyGenerator(world, forge, statProd, statClick, r, tables, ev.value as GeneratorId, "1")) {
          playSfx(world, "ui");
        }
      }
    } else if (ev.action === "buy-gen") {
      if (GENERATOR_IDS.includes(ev.value as GeneratorId)) {
        const idx = GENERATOR_IDS.indexOf(ev.value as GeneratorId);
        if (idx >= 0) r.selectedGen = idx;
        buyGenerator(world, forge, statProd, statClick, r, tables, ev.value as GeneratorId, currentBuyMode());
      }
    } else if (ev.action === "buy-upg") {
      if (UPGRADE_IDS.includes(ev.value as UpgradeId)) {
        buyUpgrade(world, forge, statProd, statClick, r, tables, ev.value as UpgradeId, currentBuyMode());
      }
    } else if (ev.action === "overdrive") {
      if (overdriveAbility !== null && og.abilities.ready(world, overdriveAbility)) {
        must(og.abilities.use(world, overdriveAbility));
      }
    } else if (ev.action === "tab") {
      r.prestigeConfirming = 0;
      r.tab = ev.value === "upgrades" ? 1 : ev.value === "prestige" ? 2 : ev.value === "live" ? 3 : 0;
      playSfx(world, "ui");
    } else if (ev.action === "drawer") {
      if (ev.value === "close") {
        r.drawerOpen = 0;
        r.prestigeConfirming = 0;
      } else if (ev.value === "open") {
        r.drawerOpen = 1;
      } else {
        r.drawerOpen = r.drawerOpen ? 0 : 1;
        if (!r.drawerOpen) r.prestigeConfirming = 0;
      }
      playSfx(world, "ui");
    } else if (ev.action === "prestige-request") {
      if (computePrestigeGain(r.runCoins, r.prestigeCount) > 0) {
        r.prestigeConfirming = 1;
        playSfx(world, "ui");
      }
    } else if (ev.action === "prestige-cancel") {
      r.prestigeConfirming = 0;
      playSfx(world, "ui");
    } else if (ev.action === "prestige-confirm") {
      performPrestige();
    } else if (ev.action === "offline-grant") {
      const parsed = Math.floor(Number(ev.value) || 60);
      const sec = Math.max(1, Math.min(MAX_OFFLINE_SEC, parsed));
      const rate = Math.max(prodRate, 1);
      r.offlineOpen = 1;
      r.offlineSeconds = sec;
      r.offlineCoins = Math.max(1, Math.round(rate * sec * OFFLINE_EFFICIENCY));
      og.assert.reachable("offline offered");
    } else if (ev.action === "offline-collect") {
      if (r.offlineOpen) {
        const gain = Math.max(0, r.offlineCoins);
        r.coins += gain;
        r.runCoins += gain;
        r.totalCoins += gain;
        r.offlineOpen = 0;
        r.offlineSeconds = 0;
        r.offlineCoins = 0;
        r.offlineClaims++;
        r.saveDirty = 1;
        if (gain > 0) {
          pushForgeFloat(gain, "#fbbf24");
          spawnVfx(world, "pickup-burst", forgeVfxPos, { scale: 1.15, tint: { r: 1.0, g: 0.85, b: 0.25 } });
          playSfx(world, "coin", { pitch: 1.12 });
        }
        og.assert.reachable("offline claimed");
      }
    } else if (ev.action === "offline-double") {
      if (r.offlineOpen && overdriveAbility !== null && og.abilities.ready(world, overdriveAbility)) {
        const ab = world.get(overdriveAbility, og.Ability);
        if (ab.ok && ab.value.charges > 0) {
          must(world.set(overdriveAbility, og.Ability, { charges: ab.value.charges - 1, rechargedTicks: 0 }));
          const gain = Math.max(0, r.offlineCoins * 2);
          r.coins += gain;
          r.runCoins += gain;
          r.totalCoins += gain;
          r.offlineOpen = 0;
          r.offlineSeconds = 0;
          r.offlineCoins = 0;
          r.offlineClaims++;
          r.saveDirty = 1;
          pushForgeFloat(gain, "#fde047");
          spawnVfx(world, "burst-ring", forgeVfxPos, { scale: 1.4, tint: { r: 1.0, g: 0.78, b: 0.2 } });
          playSfx(world, "beacon", { pitch: 1.15 });
        }
      }
    }
  }

  // Keyboard shortcuts: Space/E harvest, 1-3 buy generators, 4-7 buy upgrades.
  if (og.input.isActionJustPressed(world, "kit.harvest")) { doHarvest(false); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy1")) { buyGenerator(world, forge, statProd, statClick, r, tables, "windmill", currentBuyMode()); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy2")) { buyGenerator(world, forge, statProd, statClick, r, tables, "extractor", currentBuyMode()); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy3")) { buyGenerator(world, forge, statProd, statClick, r, tables, "conduit", currentBuyMode()); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy4")) { buyUpgrade(world, forge, statProd, statClick, r, tables, "reinforced-hammer", currentBuyMode()); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy5")) { buyUpgrade(world, forge, statProd, statClick, r, tables, "gear-tuning", currentBuyMode()); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy6")) { buyUpgrade(world, forge, statProd, statClick, r, tables, "aether-prism", currentBuyMode()); hudDirty = true; }
  if (og.input.isActionJustPressed(world, "kit.buy7")) { buyUpgrade(world, forge, statProd, statClick, r, tables, "wind-linkage", currentBuyMode()); hudDirty = true; }

  // Handle Overdrive og.AbilityUsed (from Q/R key press OR HUD Overdrive button).
  for (const used of world.events(og.AbilityUsed)) {
    if (used.ability !== overdriveAbility) continue;
    hudDirty = true;
    r.overdrives++;
    r.overdriveActive = 1;
    r.overdriveLeftTicks = OVERDRIVE_TICKS;
    r.forgePulse = 1.25;
    playSfx(world, "dash", { gain: 1.05 });
    playSfx(world, "beacon", { pitch: 1.22, gain: 0.75 });
    spawnVfx(world, "burst-ring", forgeVfxPos, { scale: 1.65, tint: { r: 1.0, g: 0.65, b: 0.14 } });
    og.camera.shake(world, 0.16);
    og.tween.squash(world, {
      entity: forge,
      impact: IS_2D ? { x: 1.24, y: 0.78, z: 1 } : { x: 1.22, y: 0.78, z: 1.22 },
      rest: { x: 1, y: 1, z: 1 },
      duration: 0.22,
      ease: "back.out",
    });
    const existing = world.find("forge/status-overdrive");
    if (existing !== null) must(world.despawn(existing));
    const status = must(world.spawn({ name: "forge/status-overdrive", parent: forge, bare: true }));
    must(world.insert(status, og.Status, {
      kind: "overdrive",
      stacking: "refresh",
      ticks: OVERDRIVE_TICKS,
      stacks: 1,
      maxStacks: 1,
      periodTicks: OVERDRIVE_PERIOD_TICKS,
    }));
    if (statProd !== null) {
      const mProd = must(world.spawn({ parent: status, bare: true }));
      must(world.insert(mProd, og.Modifier, { stat: statProd, op: "multiply", amount: 1.0 }));
    }
    if (statClick !== null) {
      const mClick = must(world.spawn({ parent: status, bare: true }));
      must(world.insert(mClick, og.Modifier, { stat: statClick, op: "multiply", amount: 1.0 }));
    }
    og.assert.reachable("overdrive triggered");
  }

  // Periodic og.StatusTicked burst feedback during Overdrive.
  for (const tick of world.events(og.StatusTicked)) {
    if (tick.target === forge && tick.kind === "overdrive") {
      r.overdriveTicks++;
      r.forgePulse = 0.85;
      spawnVfx(world, "pickup-burst", forgeVfxPos, { scale: 0.75, tint: { r: 1.0, g: 0.72, b: 0.2 } });
      og.assert.reachable("overdrive ticked");
    }
  }

  // Periodic throttled persistence in live sessions.
  if (r.saveCooldown > 0) r.saveCooldown--;
  if ((r.saveDirty && r.saveCooldown === 0) || (r.totalCoins > 0 && time.tick % 300 === 0)) {
    r.saveDirty = 0;
    r.saveCooldown = 60;
    saveWorkshopSnapshot(world, r);
  }

  // Animate central Forge + all active diorama structures deterministically.
  const speedMul = r.overdriveActive ? 2.8 : 1.0;
  r.animTime += time.scaledDt * speedMul;
  r.forgePulse = Math.max(0, r.forgePulse - time.scaledDt * 3.2);
  const tAnim = r.animTime;

  const core = world.find("forge/core");
  if (core !== null) {
    const s = 1.0 + r.forgePulse * 0.24 + math.sin(tAnim * 3.0) * 0.05;
    if (IS_2D) {
      must(world.set(core, og.Transform, {
        scale: { x: s, y: s, z: 1 },
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, 0.785398 + tAnim * 0.7),
      }));
    } else {
      must(world.set(core, og.Transform, {
        position: { x: 0, y: 2.05 + math.sin(tAnim * 2.4) * 0.14, z: 0 },
        scale: { x: s, y: s, z: s },
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, tAnim * 1.15),
      }));
    }
  }

  const halo = world.find("forge/halo");
  if (halo !== null) {
    const rateSpin = 0.8 + Math.min(3.5, prodRate * 0.06);
    if (IS_2D) {
      must(world.set(halo, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, -tAnim * rateSpin),
      }));
    } else {
      must(world.set(halo, og.Transform, {
        position: { x: 0, y: 2.05, z: 0 },
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, -tAnim * rateSpin * 1.2),
      }));
    }
  }

  for (let i = 0; i < Math.min(3, r.windmills); i++) {
    const rotor = world.find(`windmill-${i}/rotor`);
    if (rotor !== null) {
      const spin = tAnim * (2.6 + i * 0.25);
      must(world.set(rotor, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, spin),
      }));
    }
  }

  for (let i = 0; i < Math.min(3, r.extractors); i++) {
    const piston = world.find(`extractor-${i}/piston`);
    if (piston !== null) {
      const bob = math.sin(tAnim * 4.4 + i * 1.4) * (IS_2D ? 0.12 : 0.26);
      must(world.set(piston, og.Transform, {
        position: IS_2D ? { x: 0, y: bob, z: 0.03 } : { x: 0, y: 1.05 + bob, z: 0 },
      }));
    }
  }

  for (let i = 0; i < Math.min(3, r.conduits); i++) {
    const orb = world.find(`conduit-${i}/orb`);
    if (orb !== null) {
      const spin = tAnim * (1.8 + i * 0.3);
      if (IS_2D) {
        const s = 1 + math.sin(tAnim * 3.2 + i) * 0.12;
        must(world.set(orb, og.Transform, {
          scale: { x: s, y: s, z: 1 },
          quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, spin),
        }));
      } else {
        must(world.set(orb, og.Transform, {
          position: { x: 0, y: 2.25 + math.sin(tAnim * 2.8 + i) * 0.18, z: 0 },
          quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, spin),
        }));
      }
    }
  }

  // Check Milestone completion -> ResultsScreen (with Continue to enter Endless + Prestige, or Play Again -> kit_new).
  const totalGenerators = r.windmills + r.extractors + r.conduits;
  if (!r.milestoneReached && r.totalCoins >= MILESTONE_GOAL) {
    r.milestoneReached = 1;
    playSfx(world, "win");
    saveWorkshopSnapshot(world, r);
    og.assert.reachable("milestone reached");
    finishKitRun(world, {
      won: true,
      title: "kit.idle.victory",
      grade: r.overdrives > 0 && totalGenerators >= 2 ? "S" : "A",
      score: Math.round(r.totalCoins),
      best: Math.round(r.totalCoins),
      stats: [
        { id: "total", name: "kit.idle.stat.total", value: Math.round(r.totalCoins), best: true },
        { id: "rate", name: "kit.idle.stat.rate", value: Math.round(prodRate * 10) / 10, best: false, decimals: 1 },
        { id: "generators", name: "kit.idle.stat.generators", value: totalGenerators, best: false },
        { id: "overdrives", name: "kit.idle.stat.overdrives", value: r.overdrives, best: false },
      ],
    });
  }

  if (prevInternalHits.length > 0 || hits.length > 0) {
    must(hitsInternal.set(hits));
  }

  const odComp = overdriveAbility !== null ? world.get(overdriveAbility, og.Ability) : null;
  const odReady = overdriveAbility !== null && og.abilities.ready(world, overdriveAbility);
  let odCoolSec = 0;
  if (odComp?.ok && odComp.value.charges === 0 && odComp.value.rechargeTicks > 0) {
    odCoolSec = Math.ceil(Math.max(0, odComp.value.rechargeTicks - odComp.value.rechargedTicks) / 60);
  }
  const odLeftSec = Math.ceil(r.overdriveLeftTicks / 60);

  if (
    !hudDirty &&
    (prodRate !== prevHud.productionRate ||
      clickPow !== prevHud.clickPower ||
      (r.overdriveActive > 0) !== prevHud.overdriveActive ||
      odLeftSec !== prevHud.overdriveLeftSec ||
      odReady !== prevHud.overdriveReady ||
      odCoolSec !== prevHud.overdriveCoolSec ||
      (r.endless > 0) !== prevHud.endless ||
      (r.milestoneReached > 0) !== prevHud.milestoneReached ||
      r.prestigeCount !== prevHud.prestigeCount ||
      r.stardust !== prevHud.stardust ||
      (r.offlineOpen > 0) !== prevHud.offlineOpen ||
      (prodRate > 0 && time.tick % 12 === 0))
  ) {
    hudDirty = true;
  }

  if (!hudDirty) return;

  // Build HUD presentation from cached tables + live Stat/Ability components.
  const buyMode = currentBuyMode();
  const baseProdSum =
    r.windmills * tables.genById.windmill.baseRate +
    r.extractors * tables.genById.extractor.baseRate +
    r.conduits * tables.genById.conduit.baseRate;
  const effectiveProdMul = baseProdSum > 0 && prodRate > 0 ? prodRate / baseProdSum : 1;
  const prestigeMulNow = 1 + r.stardust * STARDUST_BONUS;
  const prestigeGoal = prestigeThreshold(r.prestigeCount);
  const prestigeGain = computePrestigeGain(r.runCoins, r.prestigeCount);
  const prestigeMulAfter = 1 + (r.stardust + prestigeGain) * STARDUST_BONUS;

  const boostLabel =
    effectiveProdMul > 1.01
      ? `×${effectiveProdMul % 1 === 0 ? effectiveProdMul.toFixed(0) : effectiveProdMul.toFixed(1)}`
      : "";

  const generators: IdleGeneratorItem[] = tables.generators.map((row, idx) => {
    const owned = getGenCount(r, row.id);
    const bulk = computeBulkPurchase(row.baseCost, row.costGrowth, owned, 0, r.coins, buyMode);
    const period = GENERATOR_CYCLE_SEC[row.id];
    const phase = owned > 0 ? (tAnim / period) % 1 : -1;
    const cycleRemainingSec = owned > 0 ? Math.max(0.1, period * (1 - phase) / speedMul) : 0;
    const liveRate = owned > 0 ? Math.round(owned * row.baseRate * effectiveProdMul * 10) / 10 : row.baseRate;
    return {
      id: row.id,
      nameKey: row.nameKey,
      descKey: GENERATOR_DESC_KEYS[row.id],
      icon: row.icon,
      key: String(idx + 1),
      owned,
      tier: owned > 0 ? Math.floor((owned - 1) / row.maxSlots) + 1 : 0,
      baseRate: row.baseRate,
      liveRate,
      cycle: phase,
      cycleRemainingSec,
      boost: owned > 0 ? boostLabel : "",
      buyCount: bulk.count,
      cost: bulk.cost,
      affordable: bulk.affordable,
    };
  });

  const upgrades: IdleUpgradeItem[] = tables.upgrades.map((row, idx) => {
    const level = getUpgLevel(r, row.id);
    const maxed = level >= row.maxLevel;
    const locked = row.id === "wind-linkage" && (r.windmills === 0 || r.extractors === 0);
    const bulk = locked || maxed
      ? { count: 0, cost: scaledCost(row.baseCost, row.costGrowth, level), affordable: false }
      : computeBulkPurchase(row.baseCost, row.costGrowth, level, row.maxLevel, r.coins, buyMode);
    return {
      id: row.id,
      nameKey: row.nameKey,
      descKey: row.descKey,
      icon: row.icon,
      key: String(idx + 4),
      level,
      maxLevel: row.maxLevel,
      buyCount: bulk.count,
      cost: bulk.cost,
      affordable: bulk.affordable,
      maxed,
      locked,
    };
  });

  must(hudStore.set({
    coins: r.coins,
    runCoins: r.runCoins,
    totalCoins: r.totalCoins,
    goal: MILESTONE_GOAL,
    productionRate: prodRate,
    clickPower: clickPow,
    totalGenerators,
    clicks: r.clicks,
    activeTab: tabToString(r.tab),
    selectedGen: GENERATOR_IDS[r.selectedGen] ?? "windmill",
    buyAmount: buyMode,
    drawerOpen: r.drawerOpen > 0,
    generators,
    upgrades,
    overdriveActive: r.overdriveActive > 0,
    overdriveLeftSec: odLeftSec,
    overdriveReady: odReady,
    overdriveCoolSec: odCoolSec,
    milestoneReached: r.milestoneReached > 0,
    endless: r.endless > 0,
    stardust: r.stardust,
    prestigeCount: r.prestigeCount,
    prestigeGoal,
    prestigeGain,
    prestigeReady: prestigeGain > 0,
    prestigeConfirming: r.prestigeConfirming > 0,
    prestigeMulNow,
    prestigeMulAfter,
    offlineOpen: r.offlineOpen > 0,
    offlineSeconds: r.offlineSeconds,
    offlineCoins: Math.floor(r.offlineCoins),
    hits: hitsChanged ? hits : prevHud.hits,
  }));
});

// Runs on every session state (including ResultsScreen) so Continue -> keep-playing opens Endless + Prestige cleanly,
// and live-session "new" clears any persisted workshop save.
const KeepPlaying = defineSystem("KitWorkshopResume", {
  reads: [IdleUiEvent, ShellAction],
  writes: [Run],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  for (const ev of world.events(IdleUiEvent)) {
    if (ev.action === "keep-playing" && !r.endless) {
      r.endless = 1;
      r.tab = 2; // Open Prestige tab so players immediately see their ready Ascension!
      og.assert.reachable("endless resumed");
    }
  }
  for (const ev of world.events(ShellAction)) {
    if (ev.action === "new" && canUsePlatformStore(world)) {
      saveStoreJson(world, SAVE_KEY, null);
    }
  }
});

export const kit = {
  resources: [Run],
  systems: [...og.systems.cameras, KitFraming, KeepPlaying, ...og.systems.abilities, Play],
  start(world: World) {
    must(og.input.defineAction(world, {
      name: "kit.harvest",
      label: "Harvest",
      bindings: [{ control: "Space" }, { control: "KeyE" }, { control: "pad.a" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy1",
      label: "Buy Windmill",
      bindings: [{ control: "Digit1" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy2",
      label: "Buy Extractor",
      bindings: [{ control: "Digit2" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy3",
      label: "Buy Conduit",
      bindings: [{ control: "Digit3" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy4",
      label: "Buy Hammer Forge",
      bindings: [{ control: "Digit4" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy5",
      label: "Buy Turbine Gears",
      bindings: [{ control: "Digit5" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy6",
      label: "Buy Aether Prism",
      bindings: [{ control: "Digit6" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy7",
      label: "Buy Wind-Ore Linkage",
      bindings: [{ control: "Digit7" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.overdrive",
      label: "Overdrive",
      bindings: [{ control: "KeyQ" }, { control: "KeyR" }, { control: "pad.y" }],
      bufferTicks: 8,
    }));

    must(og.table.load(world, "base/kit/tables/generators", GeneratorRow));
    must(og.table.load(world, "base/kit/tables/upgrades", UpgradeRow));
    getTables(world);
    idleHud(world);

    const camera = must(world.resource(og.Camera));
    const forge = world.find("forge")!;
    if (kitView === "top-down-2d") {
      camera.orthographic = true;
      camera.height = 11.2;
      camera.position = { x: 0, y: 0, z: 20 };
      camera.lookAt({ x: 0, y: 0, z: 0 });
      camera.background = { r: 0.06, g: 0.09, b: 0.14 };
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 34;
      camera.background = { r: 0.09, g: 0.13, b: 0.21 };
      must(world.insert(forge, og.FollowCamera, {
        offset: { x: 11.2, y: 11.8, z: 11.2 },
        lookOffset: { x: 0, y: 0.65, z: 0 },
        followRotation: false,
        smoothTime: 0,
        collide: false,
      }));
    } else {
      camera.orthographic = false;
      camera.fov = 44;
      camera.background = { r: 0.09, g: 0.13, b: 0.21 };
      must(world.insert(forge, og.OrbitCamera, {
        target: { x: 0, y: 0.85, z: 0 },
        distance: 15.2,
        minDistance: 9.0,
        maxDistance: 22.0,
        azimuth: 0.58,
        polar: 1.04,
        minPolarAngle: 0.45,
        maxPolarAngle: 1.38,
        autoRotate: true,
        autoRotateSpeed: 0.16,
        collide: false,
        enabled: true,
      }));
    }
  },
  commands: {
    idle_harvest: (world: World) => sendIdleUi(world, "harvest"),
    idle_buy_amount: (world: World, args: readonly string[]) => sendIdleUi(world, "buy-amount", args[0] ?? "1"),
    idle_buy_gen: (world: World, args: readonly string[]) => sendIdleUi(world, "buy-gen", args[0] ?? "windmill"),
    idle_buy_upg: (world: World, args: readonly string[]) => sendIdleUi(world, "buy-upg", args[0] ?? "reinforced-hammer"),
    idle_overdrive: (world: World) => sendIdleUi(world, "overdrive"),
    idle_tab: (world: World, args: readonly string[]) => sendIdleUi(world, "tab", args[0] ?? "generators"),
    idle_prestige: (world: World) => sendIdleUi(world, "prestige-confirm"),
    idle_offline_grant: (world: World, args: readonly string[]) => sendIdleUi(world, "offline-grant", args[0] ?? "60"),
    idle_offline_collect: (world: World) => sendIdleUi(world, "offline-collect"),
    idle_offline_double: (world: World) => sendIdleUi(world, "offline-double"),
    idle_keep_playing: (world: World) => {
      sendIdleUi(world, "keep-playing");
      sendShell(world, "resume");
    },
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const od = world.find("forge/ability-overdrive");
    const odComp = od !== null ? world.get(od, og.Ability) : null;
    const hud = og.ui.scope(world, "kit").get(idleHud(world));
    return {
      coins: Math.floor(r.coins),
      runCoins: Math.floor(r.runCoins),
      totalCoins: Math.floor(r.totalCoins),
      productionRate: Math.round(r.productionRate * 10) / 10,
      clickPower: Math.round(r.clickPower * 10) / 10,
      clicks: r.clicks,
      worldClicks: r.worldClicks,
      floatingCount: hud.hits.length,
      buyAmount: buyModeString(r.buyAmountMode) === "max" ? "max" : `x${buyModeString(r.buyAmountMode)}`,
      generators: r.windmills + r.extractors + r.conduits,
      windmills: r.windmills,
      extractors: r.extractors,
      conduits: r.conduits,
      visibleSlots: r.visibleSlots,
      upgHammer: r.upgHammer,
      upgGears: r.upgGears,
      upgPrism: r.upgPrism,
      upgSynergy: r.upgSynergy,
      overdrives: r.overdrives,
      overdriveActive: r.overdriveActive,
      overdriveTicks: r.overdriveTicks,
      overdriveCharges: odComp?.ok ? odComp.value.charges : 0,
      milestoneReached: r.milestoneReached,
      endless: r.endless,
      stardust: r.stardust,
      prestigeCount: r.prestigeCount,
      prestigeReady: computePrestigeGain(r.runCoins, r.prestigeCount) > 0 ? 1 : 0,
      offlineOpen: r.offlineOpen,
      offlineCoins: Math.floor(r.offlineCoins),
      offlineClaims: r.offlineClaims,
    };
  },
};
