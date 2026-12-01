import { og, math, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import { must, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { KitFraming } from "./kit-framing.ts";
import { ShellAction, sendShell } from "./shell-state.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { GeneratorRow, UpgradeRow } from "./schema/economy.ts";
import { IdleUiEvent, idleHud, sendIdleUi, type IdleGeneratorItem, type IdleUpgradeItem } from "./hud-state.ts";

export { GeneratorRow, UpgradeRow } from "./schema/economy.ts";
export { sendIdleUi } from "./hud-state.ts";

const IS_2D = kitForm === "2d";
const MILESTONE_GOAL = 200;
const OVERDRIVE_TICKS = 180;
const OVERDRIVE_PERIOD_TICKS = 30;
const BASE_CLICK_POWER = 2;

const GENERATOR_IDS = ["windmill", "extractor", "conduit"] as const;
const UPGRADE_IDS = ["reinforced-hammer", "gear-tuning", "aether-prism"] as const;

type GeneratorId = (typeof GENERATOR_IDS)[number];
type UpgradeId = (typeof UPGRADE_IDS)[number];

const Run = defineResource("WorkshopRun", {
  coins: f32(0),
  totalCoins: f32(0),
  productionRate: f32(0),
  clickPower: f32(BASE_CLICK_POWER),
  clicks: u32(0),
  windmills: u32(0),
  extractors: u32(0),
  conduits: u32(0),
  upgHammer: u32(0),
  upgGears: u32(0),
  upgPrism: u32(0),
  overdrives: u32(0),
  overdriveTicks: u32(0),
  overdriveActive: u32(0),
  overdriveLeftTicks: u32(0),
  milestoneReached: u32(0),
  endless: u32(0),
  prestigeTier: u32(0),
  tab: u32(0),
  visibleSlots: u32(0),
  animTime: f32(0),
  forgePulse: f32(0),
});

function scaledCost(baseCost: number, growth: number, owned: number): number {
  let cost = baseCost;
  for (let i = 0; i < owned; i++) cost *= growth;
  return Math.round(cost);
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

function getUpgLevel(r: { upgHammer: number; upgGears: number; upgPrism: number }, id: UpgradeId): number {
  if (id === "reinforced-hammer") return r.upgHammer;
  if (id === "gear-tuning") return r.upgGears;
  return r.upgPrism;
}

function setUpgLevel(r: { upgHammer: number; upgGears: number; upgPrism: number }, id: UpgradeId, next: number) {
  if (id === "reinforced-hammer") r.upgHammer = next;
  else if (id === "gear-tuning") r.upgGears = next;
  else r.upgPrism = next;
}

function syncDioramaSlot(world: World, slotName: string, active: boolean, tierBoost: number) {
  const e = world.find(slotName);
  if (e === null) return;
  if (!active) {
    must(world.set(e, og.Transform, { scale: { x: 0.0001, y: 0.0001, z: 0.0001 } }));
    return;
  }
  const s = 1 + Math.min(0.24, tierBoost * 0.06);
  must(world.set(e, og.Transform, { scale: { x: s, y: s, z: s } }));
}

function buyGenerator(
  world: World,
  forge: Entity,
  statProd: Entity | null,
  r: {
    coins: number;
    windmills: number;
    extractors: number;
    conduits: number;
    visibleSlots: number;
    forgePulse: number;
  },
  id: GeneratorId,
): boolean {
  const rowEntity = must(og.table.row(world, "base/kit/tables/generators", id));
  const row = must(og.table.get(world, rowEntity, GeneratorRow));
  const owned = getGenCount(r, id);
  const cost = scaledCost(row.baseCost, row.costGrowth, owned);
  if (r.coins < cost) return false;
  r.coins -= cost;
  const next = owned + 1;
  setGenCount(r, id, next);
  if (statProd !== null) {
    const mod = must(world.spawn({ parent: forge, bare: true }));
    must(world.insert(mod, og.Modifier, { stat: statProd, op: "add", amount: row.baseRate }));
  }
  const slotIdx = Math.min(next - 1, row.maxSlots - 1);
  const extraTier = Math.max(0, next - row.maxSlots);
  syncDioramaSlot(world, `${row.slotPrefix}-${slotIdx}`, true, extraTier);
  r.visibleSlots =
    Math.min(3, r.windmills) +
    Math.min(3, r.extractors) +
    Math.min(3, r.conduits);
  r.forgePulse = 1.0;
  sound(world);
  og.assert.reachable("generator bought");
  og.assert.reachable(`generator ${id} bought`);
  return true;
}

function buyUpgrade(
  world: World,
  forge: Entity,
  statProd: Entity | null,
  statClick: Entity | null,
  r: {
    coins: number;
    upgHammer: number;
    upgGears: number;
    upgPrism: number;
    forgePulse: number;
  },
  id: UpgradeId,
): boolean {
  const rowEntity = must(og.table.row(world, "base/kit/tables/upgrades", id));
  const row = must(og.table.get(world, rowEntity, UpgradeRow));
  const level = getUpgLevel(r, id);
  if (level >= row.maxLevel) return false;
  const cost = scaledCost(row.baseCost, row.costGrowth, level);
  if (r.coins < cost) return false;
  r.coins -= cost;
  setUpgLevel(r, id, level + 1);
  const targetStat = row.targetStat === "click" ? statClick : statProd;
  const op = row.modOp === "percent" ? "percent" : row.modOp === "multiply" ? "multiply" : "add";
  if (targetStat !== null) {
    const mod = must(world.spawn({ parent: forge, bare: true }));
    must(world.insert(mod, og.Modifier, { stat: targetStat, op, amount: row.modAmount }));
  }
  r.forgePulse = 1.0;
  sound(world);
  og.assert.reachable("upgrade bought");
  og.assert.reachable(`upgrade ${id} bought`);
  return true;
}

const Play = defineSystem("KitWorkshop", {
  state: "session",
  value: "playing",
  after: ["og.abilities"],
  reads: [og.Input, IdleUiEvent, og.AbilityUsed, og.StatusTicked],
  writes: [Run, ShellAction, og.Transform, og.Stat, og.Modifier, og.Ability, og.AbilityUsed, og.Status, og.Parent],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const forge = world.find("forge");
  if (forge === null) return;

  const statProd = world.find("forge/stat-production");
  const statClick = world.find("forge/stat-click");
  const overdriveAbility = world.find("forge/ability-overdrive");

  // Sync live engine-computed og.Stat values (base + all generator, upgrade, prestige & overdrive og.Modifiers).
  const prodRate = Math.max(0, statValue(world, statProd, 0, true));
  const clickPow = Math.max(1, statValue(world, statClick, BASE_CLICK_POWER, false));
  r.productionRate = prodRate;
  r.clickPower = clickPow;

  // Passive deterministic tick income driven by engine-computed Stat.value.
  if (prodRate > 0 && time.scaledDt > 0) {
    const earned = prodRate * time.scaledDt;
    r.coins += earned;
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

  const doHarvest = () => {
    r.coins += clickPow;
    r.totalCoins += clickPow;
    r.clicks++;
    r.forgePulse = 1.0;
    sound(world);
    og.assert.reachable("manual harvest");
  };

  // Process UI button clicks & deterministic playtest commands.
  for (const ev of world.events(IdleUiEvent)) {
    if (ev.action === "harvest") {
      doHarvest();
    } else if (ev.action === "buy-gen") {
      if (GENERATOR_IDS.includes(ev.value as GeneratorId)) {
        buyGenerator(world, forge, statProd, r, ev.value as GeneratorId);
      }
    } else if (ev.action === "buy-upg") {
      if (UPGRADE_IDS.includes(ev.value as UpgradeId)) {
        buyUpgrade(world, forge, statProd, statClick, r, ev.value as UpgradeId);
      }
    } else if (ev.action === "overdrive") {
      if (overdriveAbility !== null && og.abilities.ready(world, overdriveAbility)) {
        must(og.abilities.use(world, overdriveAbility));
      }
    } else if (ev.action === "tab") {
      r.tab = ev.value === "upgrades" ? 1 : 0;
    }
  }

  // Keyboard shortcuts: Space/E harvest, 1-3 buy generators, 4-6 buy upgrades.
  if (og.input.isActionJustPressed(world, "kit.harvest")) doHarvest();
  if (og.input.isActionJustPressed(world, "kit.buy1")) buyGenerator(world, forge, statProd, r, "windmill");
  if (og.input.isActionJustPressed(world, "kit.buy2")) buyGenerator(world, forge, statProd, r, "extractor");
  if (og.input.isActionJustPressed(world, "kit.buy3")) buyGenerator(world, forge, statProd, r, "conduit");
  if (og.input.isActionJustPressed(world, "kit.buy4")) {
    if (!buyUpgrade(world, forge, statProd, statClick, r, "reinforced-hammer")) {
      if (!buyUpgrade(world, forge, statProd, statClick, r, "gear-tuning")) {
        buyUpgrade(world, forge, statProd, statClick, r, "aether-prism");
      }
    }
  }
  if (og.input.isActionJustPressed(world, "kit.buy5")) buyUpgrade(world, forge, statProd, statClick, r, "gear-tuning");
  if (og.input.isActionJustPressed(world, "kit.buy6")) buyUpgrade(world, forge, statProd, statClick, r, "aether-prism");

  // Handle Overdrive og.AbilityUsed (from Q/R key press OR HUD Overdrive button).
  for (const used of world.events(og.AbilityUsed)) {
    if (used.ability !== overdriveAbility) continue;
    r.overdrives++;
    r.overdriveActive = 1;
    r.overdriveLeftTicks = OVERDRIVE_TICKS;
    r.forgePulse = 1.25;
    sound(world);
    og.camera.shake(world, 0.16);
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
      og.assert.reachable("overdrive ticked");
    }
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

  // Check Milestone completion -> ResultsScreen (with Continue to keep playing or Play Again -> kit_new).
  const totalGenerators = r.windmills + r.extractors + r.conduits;
  if (!r.milestoneReached && r.totalCoins >= MILESTONE_GOAL) {
    r.milestoneReached = 1;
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

  // Build HUD presentation from tables + live Stat/Ability components.
  const generators: IdleGeneratorItem[] = GENERATOR_IDS.map((id, idx) => {
    const row = must(og.table.get(world, must(og.table.row(world, "base/kit/tables/generators", id)), GeneratorRow));
    const owned = getGenCount(r, id);
    const cost = scaledCost(row.baseCost, row.costGrowth, owned);
    return {
      id,
      nameKey: row.nameKey,
      icon: row.icon,
      key: String(idx + 1),
      owned,
      cost,
      rate: row.baseRate,
      affordable: r.coins >= cost,
    };
  });

  const upgrades: IdleUpgradeItem[] = UPGRADE_IDS.map((id, idx) => {
    const row = must(og.table.get(world, must(og.table.row(world, "base/kit/tables/upgrades", id)), UpgradeRow));
    const level = getUpgLevel(r, id);
    const maxed = level >= row.maxLevel;
    const cost = scaledCost(row.baseCost, row.costGrowth, level);
    return {
      id,
      nameKey: row.nameKey,
      descKey: row.descKey,
      icon: row.icon,
      key: String(idx + 4),
      level,
      maxLevel: row.maxLevel,
      cost,
      affordable: !maxed && r.coins >= cost,
      maxed,
    };
  });

  const odComp = overdriveAbility !== null ? world.get(overdriveAbility, og.Ability) : null;
  const odReady = overdriveAbility !== null && og.abilities.ready(world, overdriveAbility);
  let odCoolSec = 0;
  if (odComp?.ok && odComp.value.charges === 0 && odComp.value.rechargeTicks > 0) {
    odCoolSec = Math.ceil(Math.max(0, odComp.value.rechargeTicks - odComp.value.rechargedTicks) / 60);
  }

  must(idleHud(world).set({
    coins: r.coins,
    totalCoins: r.totalCoins,
    goal: MILESTONE_GOAL,
    productionRate: prodRate,
    clickPower: clickPow,
    totalGenerators,
    clicks: r.clicks,
    activeTab: r.tab === 1 ? "upgrades" : "generators",
    generators,
    upgrades,
    overdriveActive: r.overdriveActive > 0,
    overdriveLeftSec: Math.ceil(r.overdriveLeftTicks / 60),
    overdriveReady: odReady,
    overdriveCoolSec: odCoolSec,
    endless: r.endless > 0,
    prestigeTier: r.prestigeTier,
  }));
});

// Runs on every session state (including ResultsScreen) so Continue -> keep-playing applies before returning to playing.
const KeepPlaying = defineSystem("KitWorkshopResume", {
  reads: [IdleUiEvent],
  writes: [Run, og.Stat, og.Modifier, og.Parent],
}, (_q, _time, world) => {
  const r = must(world.resource(Run));
  const forge = world.find("forge");
  if (forge === null) return;
  const statProd = world.find("forge/stat-production");
  for (const ev of world.events(IdleUiEvent)) {
    if (ev.action === "keep-playing" && !r.endless) {
      r.endless = 1;
      r.prestigeTier++;
      if (statProd !== null) {
        const mod = must(world.spawn({ parent: forge, bare: true }));
        must(world.insert(mod, og.Modifier, { stat: statProd, op: "percent", amount: 0.5 }));
      }
      og.assert.reachable("endless resumed");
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
      label: "Buy Upgrade 1",
      bindings: [{ control: "Digit4" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy5",
      label: "Buy Upgrade 2",
      bindings: [{ control: "Digit5" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.buy6",
      label: "Buy Upgrade 3",
      bindings: [{ control: "Digit6" }],
    }));
    must(og.input.defineAction(world, {
      name: "kit.overdrive",
      label: "Overdrive",
      bindings: [{ control: "KeyQ" }, { control: "KeyR" }, { control: "pad.y" }],
      bufferTicks: 8,
    }));

    must(og.table.load(world, "base/kit/tables/generators", GeneratorRow));
    must(og.table.load(world, "base/kit/tables/upgrades", UpgradeRow));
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
    idle_buy_gen: (world: World, args: readonly string[]) => sendIdleUi(world, "buy-gen", args[0] ?? "windmill"),
    idle_buy_upg: (world: World, args: readonly string[]) => sendIdleUi(world, "buy-upg", args[0] ?? "reinforced-hammer"),
    idle_overdrive: (world: World) => sendIdleUi(world, "overdrive"),
    idle_keep_playing: (world: World) => {
      sendIdleUi(world, "keep-playing");
      sendShell(world, "resume");
    },
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const od = world.find("forge/ability-overdrive");
    const odComp = od !== null ? world.get(od, og.Ability) : null;
    return {
      coins: Math.floor(r.coins),
      totalCoins: Math.floor(r.totalCoins),
      productionRate: Math.round(r.productionRate * 10) / 10,
      clickPower: Math.round(r.clickPower),
      clicks: r.clicks,
      generators: r.windmills + r.extractors + r.conduits,
      windmills: r.windmills,
      extractors: r.extractors,
      conduits: r.conduits,
      visibleSlots: r.visibleSlots,
      upgHammer: r.upgHammer,
      upgGears: r.upgGears,
      upgPrism: r.upgPrism,
      overdrives: r.overdrives,
      overdriveActive: r.overdriveActive,
      overdriveTicks: r.overdriveTicks,
      overdriveCharges: odComp?.ok ? odComp.value.charges : 0,
      milestoneReached: r.milestoneReached,
      endless: r.endless,
      prestigeTier: r.prestigeTier,
    };
  },
};
