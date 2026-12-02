import { og, math, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import {
  clamp,
  loadBestScore,
  must,
  playSfx,
  pollBestScore,
  position,
  saveBestScore,
  spawnVfx,
} from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { KitFraming } from "./kit-framing.ts";
import { kitForm, kitView } from "./kit-config.ts";
import {
  buildDrivenMapPath,
  CIRCUIT_LENGTH_M,
  formatGap,
  formatRaceTime,
  RACER_COUNT,
  toMapPoint,
  TOTAL_LAPS,
} from "./track.ts";
import { racingHud, type TrackMapCar } from "./hud-state.ts";

const IS_2D = kitForm === "2d";
const BASE_MAX_SPEED = 24;
const BOOST_MAX_SPEED = 34;
const BOOST_ABILITY_TICKS = 50;
const BOOST_PAD_TICKS = 44;
const DRIFT_MINI_TICKS = 30;
const DRIFT_SUPER_TICKS = 44;
const BOOST_RECHARGE_TICKS = 150;
const BOOST_LOCK_TICKS = 45;
const COUNTDOWN_STEP_TICKS = 24; // 0.4s per count (3-2-1 = 1.2s total)
const COUNTDOWN_TOTAL_TICKS = COUNTDOWN_STEP_TICKS * 3;
const DRIFT_TIER1 = 0.45;
const DRIFT_TIER2 = 0.9;
const RIVAL1_START_OFFSET = 2.8;
const RIVAL2_START_OFFSET = 8.4;
const RIVAL1_SPEED = 18.2;
const RIVAL2_SPEED = 16.0;
const BEST_TIME_KEY = "kit.racing.bestTime";
const BEST_LAP_KEY = "kit.racing.bestLap";

const Run = defineResource("RaceRun", {
  countdownTicks: u32(COUNTDOWN_TOTAL_TICKS),
  countdownStep: u32(4),
  countdownFigure: u32(3),
  lap: u32(1),
  nextCp: u32(1),
  checkpoints: u32(),
  boosts: u32(),
  boostRecharges: u32(),
  lastCharges: u32(2),
  padHits: u32(),
  driftBoosts: u32(),
  driftBonusScore: u32(),
  driftCharge: f32(),
  driftSparkCool: u32(),
  rivalBumps: u32(),
  wallScrapes: u32(),
  bumpCool: u32(),
  scrapeCool: u32(),
  engineCool: u32(),
  accelerated: u32(),
  steered: u32(),
  rivalMoved: u32(),
  ended: u32(),
  won: u32(),
  rank: u32(2),
  startRank: u32(2),
  finishRank: u32(),
  raceTime: f32(),
  lapTime: f32(),
  lastLapTime: f32(),
  bestLapTime: f32(),
  bestRaceTime: f32(),
  bestLoaded: u32(),
  bestTimeReq: u32(),
  bestLapReq: u32(),
  freshBest: u32(),
  sectorIndex: u32(),
  boostTicks: u32(),
  padCool0: u32(),
  padCool1: u32(),
  speed: f32(),
  heading: f32(),
  playerProgress: f32(),
  rival1LastDist: f32(),
  rival1Total: f32(-RIVAL1_START_OFFSET),
  rival2LastDist: f32(),
  rival2Total: f32(-RIVAL2_START_OFFSET),
  bannerKind: u32(5), // 0 none, 1 go, 2 finalLap, 3 finish, 4 padBoost, 5 countdown
  bannerAt: u32(1),
  bannerTicks: u32(COUNTDOWN_STEP_TICKS + 4),
  bonusKind: u32(), // 0 none, 1 miniTurbo, 2 superDrift
  bonusAt: u32(),
  bonusTicks: u32(),
  hudTick: u32(),
});

function hasEntity(list: readonly Entity[], target: Entity): boolean {
  for (let i = 0; i < list.length; i++) {
    if (list[i] === target) return true;
  }
  return false;
}

function computeProgress(lap: number, nextCp: number, nearestT: number): number {
  // On the launch grid just behind cp-0, nearestT wraps near 0.97 -> map to negative pre-start progress.
  if (lap === 1 && nextCp === 1 && nearestT > 0.72) {
    return nearestT - 1;
  }
  // Guard against wrap jitter right before crossing cp-0 at the end of a lap.
  if (nextCp === 4 && nearestT < 0.25) {
    return lap - 0.01;
  }
  return (lap - 1) + nearestT;
}

function advanceRival(
  world: World,
  entity: Entity | null,
  pathName: string,
  prevDist: number,
  prevTotal: number,
  playing: boolean,
): { dist: number; total: number; progress: number; x: number; z: number; headingDeg: number } {
  if (entity === null) {
    return { dist: prevDist, total: prevTotal, progress: 0, x: -22.5, z: 4.4, headingDeg: 0 };
  }
  const path = must(og.path.find(world, pathName));
  const len = Math.max(1, must(og.path.length(world, path)));
  const pf = must(world.get(entity, og.PathFollower));
  if (pf.playing !== playing) {
    must(world.set(entity, og.PathFollower, { playing }));
  }
  const d = pf.distance;
  let delta = d - prevDist;
  if (delta < -len * 0.5) delta += len;
  else if (delta > len * 0.5) delta -= len;
  const total = playing && delta > 0 ? prevTotal + delta : prevTotal;
  const t = d / len;
  const sample = must(og.path.sample(world, path, t));
  if (IS_2D) {
    const angleZ = math.atan2(-sample.tangent.x, sample.tangent.y);
    must(world.set(entity, og.Transform, {
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, angleZ),
    }));
  }
  const pos = position(world, entity);
  const x3 = pos.x;
  const z3 = IS_2D ? -pos.y : pos.z;
  const tx = sample.tangent.x;
  const tz = IS_2D ? -sample.tangent.y : sample.tangent.z;
  const headingDeg = math.atan2(tx, -tz) * (180 / 3.141592653589793);
  return { dist: d, total, progress: total / len, x: x3, z: z3, headingDeg };
}

const Drive = defineSystem("KitRaceDrive", {
  state: "session",
  value: "playing",
  after: ["og.abilities"],
  reads: [og.Input, og.Contact, og.AbilityUsed],
  writes: [
    Run,
    ShellAction,
    og.Vehicle,
    og.Velocity,
    og.Transform,
    og.PathFollower,
    og.Ability,
    og.FollowCamera,
    og.Camera,
    og.Vfx,
  ],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null) return;

  const dt = time.scaledDt;

  // Lazily load persisted best race/lap times from platform store.
  if (r.bestLoaded === 0) {
    r.bestLoaded = 1;
    r.bestTimeReq = loadBestScore(world, BEST_TIME_KEY);
    r.bestLapReq = loadBestScore(world, BEST_LAP_KEY);
  }
  if (r.bestTimeReq > 0) {
    const polled = pollBestScore(world, r.bestTimeReq, r.bestRaceTime, { lowerIsBetter: true });
    if (polled.done) {
      r.bestRaceTime = polled.best;
      r.bestTimeReq = 0;
    }
  }
  if (r.bestLapReq > 0) {
    const polled = pollBestScore(world, r.bestLapReq, r.bestLapTime, { lowerIsBetter: true });
    if (polled.done) {
      r.bestLapTime = polled.best;
      r.bestLapReq = 0;
    }
  }

  // Deterministic 3-2-1-GO start countdown holding the grid.
  if (r.ended === 0 && r.countdownTicks > 0) {
    const step = Math.ceil(r.countdownTicks / COUNTDOWN_STEP_TICKS);
    if (step !== r.countdownStep) {
      r.countdownStep = step;
      r.countdownFigure = step;
      r.bannerKind = 5;
      r.bannerAt++;
      r.bannerTicks = COUNTDOWN_STEP_TICKS + 4;
      playSfx(world, "beat", { pitch: 0.94 + (3 - step) * 0.08, gain: 0.9 });
    }
    r.countdownTicks--;
    if (r.countdownTicks === 0) {
      r.countdownStep = 0;
      r.countdownFigure = 0;
      r.bannerKind = 1;
      r.bannerAt++;
      r.bannerTicks = 55;
      playSfx(world, "accent", { pitch: 1.15, gain: 1.0 });
      og.assert.reachable("countdown finished");
    }
  }

  const racing = r.ended === 0 && r.countdownTicks === 0;
  const boostEntity = world.find("kit-boost")!;
  const rival1 = world.find("rival-1");
  const rival2 = world.find("rival-2");
  const groundCol = world.find("kit-backdrop/ground-col");
  const heroPos = position(world, hero);

  // Track turbo boost Ability usage and charge recovery.
  for (const ev of world.events(og.AbilityUsed)) {
    if (ev.ability === boostEntity && racing) {
      r.boostTicks = Math.max(r.boostTicks, BOOST_ABILITY_TICKS);
      r.boosts++;
      playSfx(world, "dash", { pitch: 1.12, gain: 1.0 });
      spawnVfx(world, "burst-ring", heroPos, {
        scale: 1.35,
        tint: { r: 0.16, g: 0.88, b: 1.0 },
      });
      og.camera.shake(world, 0.14);
      og.assert.reachable("turbo boost used");
    }
  }
  const boostAb = must(world.get(boostEntity, og.Ability));
  if (boostAb.charges > r.lastCharges) {
    r.boostRecharges++;
    og.assert.reachable("boost recharged");
  }
  r.lastCharges = boostAb.charges;

  // Read player driving inputs (WASD / Arrows / Gamepad / Touch).
  const rawDrive = og.input.actionVector(world, "kit.drive");
  const maxAxis = Math.max(Math.abs(rawDrive.x), Math.abs(rawDrive.y));
  const diagScale = maxAxis > 0.01 ? math.sqrt(rawDrive.x * rawDrive.x + rawDrive.y * rawDrive.y) / maxAxis : 1;
  const drifting = og.input.actionValue(world, "kit.drift") > 0.5;
  const rawThrottle = clamp(rawDrive.y * diagScale, -1, 1);
  const throttleIn = racing ? rawThrottle : 0;
  const steerIn = racing ? clamp(rawDrive.x * diagScale, -1, 1) : 0;
  if (racing && throttleIn > 0.2) {
    r.accelerated = 1;
    og.assert.reachable("kart accelerated");
  }
  if (racing && Math.abs(steerIn) > 0.2) {
    r.steered = 1;
    og.assert.reachable("kart steered");
  }

  // Advance timers & cooldowns.
  if (racing && dt > 0) {
    r.raceTime += dt;
    r.lapTime += dt;
  }
  if (r.boostTicks > 0) r.boostTicks--;
  if (r.padCool0 > 0) r.padCool0--;
  if (r.padCool1 > 0) r.padCool1--;
  if (r.bumpCool > 0) r.bumpCool--;
  if (r.scrapeCool > 0) r.scrapeCool--;
  if (r.driftSparkCool > 0) r.driftSparkCool--;
  if (r.bannerTicks > 0) {
    r.bannerTicks--;
    if (r.bannerTicks === 0 && r.ended === 0 && r.countdownTicks === 0) r.bannerKind = 0;
  }
  if (r.bonusTicks > 0) {
    r.bonusTicks--;
    if (r.bonusTicks === 0) r.bonusKind = 0;
  }

  // Detect solid contacts: rival bumps and barrier wall scrapes.
  let wallContact = false;
  let bumpPushX = 0;
  let bumpPushY = 0;
  let bumpPushZ = 0;
  if (racing) {
    for (const ev of world.events(og.Contact)) {
      if (ev.sensor !== 0) continue;
      if (ev.a !== hero && ev.b !== hero) continue;
      const other = ev.a === hero ? ev.b : ev.a;
      if (other === rival1 || other === rival2) {
        const rp = position(world, other);
        const dx = heroPos.x - rp.x;
        const dy = IS_2D ? heroPos.y - rp.y : 0;
        const dz = IS_2D ? 0 : heroPos.z - rp.z;
        const dist = math.sqrt(dx * dx + dy * dy + dz * dz) || 1;
        bumpPushX += (dx / dist) * 5.2;
        bumpPushY += (dy / dist) * 5.2;
        bumpPushZ += (dz / dist) * 5.2;
        if (r.bumpCool === 0) {
          r.bumpCool = 20;
          r.rivalBumps++;
          const mid = {
            x: (heroPos.x + rp.x) * 0.5,
            y: (heroPos.y + rp.y) * 0.5,
            z: (heroPos.z + rp.z) * 0.5,
          };
          playSfx(world, "hit", { pitch: 0.96, gain: 0.95 });
          spawnVfx(world, "hit-spark", mid, {
            scale: 1.2,
            tint: { r: 1.0, g: 0.78, b: 0.28 },
          });
          og.camera.shake(world, 0.18);
          og.assert.reachable("rival bumped");
        }
      } else if (other !== groundCol) {
        wallContact = true;
      }
    }
  }

  // Detect boost pad sensor overlaps via og.physics.sensorContents.
  if (racing) {
    for (let i = 0; i < 2; i++) {
      const cool = i === 0 ? r.padCool0 : r.padCool1;
      if (cool > 0) continue;
      const pad = world.find(i === 0 ? "boost-0" : "boost-1");
      if (pad === null) continue;
      const occ = must(og.physics.sensorContents(world, pad));
      if (hasEntity(occ, hero)) {
        r.boostTicks = Math.max(r.boostTicks, BOOST_PAD_TICKS);
        if (i === 0) r.padCool0 = 60;
        else r.padCool1 = 60;
        r.padHits++;
        r.bannerKind = 4;
        r.bannerAt++;
        r.bannerTicks = 45;
        playSfx(world, "dash", { pitch: 1.28, gain: 1.0 });
        spawnVfx(world, "burst-ring", heroPos, {
          scale: 1.5,
          tint: { r: 0.18, g: 0.96, b: 0.62 },
        });
        og.camera.shake(world, 0.12);
        og.assert.reachable("boost pad triggered");
      }
    }
  }

  // Compute nearest centerline point for off-track/wall drag & progress tracking.
  const centerPath = must(og.path.find(world, "center-line"));
  const nearest = must(og.path.nearest(world, centerPath, heroPos));
  const trackSample = must(og.path.sample(world, centerPath, nearest.t));
  // Genuine off-track/wall-scrape zone past 3.7m from centerline (NO speed floor or autopilot steering!).
  const offTrack = racing ? clamp((nearest.distance - 3.7) / 1.35, 0, 1) : 0;

  // Drift-Charge Mini-Turbo: holding drift while cornering builds charge; releasing fires a mini-turbo!
  const activeDrift = racing && drifting && r.speed > 6.5 && Math.abs(steerIn) > 0.18;
  if (activeDrift) {
    const prevCharge = r.driftCharge;
    r.driftCharge = clamp(r.driftCharge + dt * (0.95 + Math.abs(steerIn) * 0.45), 0, 1);
    if (prevCharge < DRIFT_TIER1 && r.driftCharge >= DRIFT_TIER1) {
      playSfx(world, "ui", { pitch: 1.38, gain: 0.55 });
    }
    if (prevCharge < DRIFT_TIER2 && r.driftCharge >= DRIFT_TIER2) {
      playSfx(world, "accent", { pitch: 1.45, gain: 0.68 });
    }
    if (r.driftCharge >= 0.22 && r.driftSparkCool === 0) {
      r.driftSparkCool = 8;
      const tier2 = r.driftCharge >= DRIFT_TIER2;
      spawnVfx(world, "hit-spark", heroPos, {
        scale: tier2 ? 1.05 : 0.72,
        tint: tier2 ? { r: 1.0, g: 0.78, b: 0.18 } : { r: 0.18, g: 0.86, b: 1.0 },
      });
    }
  } else if (racing && !drifting && r.driftCharge >= DRIFT_TIER1) {
    const superDrift = r.driftCharge >= DRIFT_TIER2;
    r.boostTicks = Math.max(r.boostTicks, superDrift ? DRIFT_SUPER_TICKS : DRIFT_MINI_TICKS);
    r.driftBoosts++;
    r.driftBonusScore += superDrift ? 500 : 250;
    r.bonusKind = superDrift ? 2 : 1;
    r.bonusAt++;
    r.bonusTicks = 65;
    r.driftCharge = 0;
    playSfx(world, "dash", { pitch: superDrift ? 1.26 : 1.06, gain: 0.95 });
    spawnVfx(world, "burst-ring", heroPos, {
      scale: superDrift ? 1.45 : 1.15,
      tint: superDrift ? { r: 1.0, g: 0.78, b: 0.18 } : { r: 0.16, g: 0.88, b: 1.0 },
    });
    og.camera.shake(world, superDrift ? 0.15 : 0.10);
    og.assert.reachable("drift mini-turbo");
  } else if (!drifting || !racing || r.speed <= 5.0) {
    r.driftCharge = Math.max(0, r.driftCharge - dt * 2.4);
  }

  // Apply vehicle physics (3D/2.5D: og.Vehicle; 2D: deterministic arcade kart on Rapier2D dynamic body).
  let speedMps = 0;
  let playerHeadingDeg = 0;
  if (!IS_2D) {
    const vel3 = must(world.get(hero, og.Velocity));
    const sh = math.sin(r.heading);
    const ch = math.cos(r.heading);
    // Heading 0 faces -Z; +heading turns clockwise (right -> +X).
    // Forward = (sin h, -cos h), Right = (cos h, sin h).
    let fwdSpeed = vel3.linear.x * sh - vel3.linear.z * ch;
    let latSpeed = vel3.linear.x * ch + vel3.linear.z * sh;
    const isBoost = r.boostTicks > 0;
    const baseCap = isBoost ? BOOST_MAX_SPEED : BASE_MAX_SPEED;
    const wallCap =
      offTrack > 0 || wallContact
        ? Math.max(8.5, baseCap * (1 - offTrack * 0.60 - (wallContact ? 0.25 : 0)))
        : baseCap;
    const accel = isBoost ? 32 : 19;

    let throttle = 0;
    let brake = 0;
    if (r.ended === 0 && r.countdownTicks > 0) {
      brake = 1.0;
      fwdSpeed = 0;
      latSpeed = 0;
    } else if (!racing) {
      brake = 1.0;
      fwdSpeed *= Math.max(0, 1 - 4.5 * dt);
      latSpeed *= Math.max(0, 1 - 9.5 * dt);
    } else {
      if (throttleIn > 0.05) {
        throttle = isBoost ? Math.max(throttleIn, 0.88) : throttleIn;
        fwdSpeed += throttleIn * accel * dt;
      } else if (throttleIn < -0.05) {
        brake = fwdSpeed > 0.5 ? -throttleIn : 0;
        throttle = fwdSpeed <= 0.5 ? throttleIn * 0.6 : 0;
        fwdSpeed += throttleIn * (fwdSpeed > 0.5 ? 26 : 12) * dt;
      }
      if (isBoost && fwdSpeed < wallCap) {
        fwdSpeed = Math.min(wallCap, fwdSpeed + 22 * dt);
      }
      // Genuine wall-scrape / off-track slowdown (no rail autopilot or speed floor!).
      const drag = 0.52 + offTrack * 2.6 + (wallContact ? 2.4 : 0);
      fwdSpeed *= Math.max(0, 1 - drag * dt);
    }
    fwdSpeed = clamp(fwdSpeed, -9, wallCap);

    const steerScale = clamp(Math.abs(fwdSpeed) / 6.5, 0, 1) * (fwdSpeed >= -0.1 ? 1 : -1);
    const turnRate = (drifting ? 3.25 : 2.55) / (1 + 0.010 * Math.abs(fwdSpeed));
    r.heading += steerIn * turnRate * steerScale * dt;

    latSpeed *= Math.max(0, 1 - (drifting ? 3.2 : 9.5) * dt);
    const sh2 = math.sin(r.heading);
    const ch2 = math.cos(r.heading);
    let unstickX = 0;
    let unstickZ = 0;
    if (wallContact) {
      const toCx = trackSample.position.x - heroPos.x;
      const toCz = trackSample.position.z - heroPos.z;
      const toCLen = math.sqrt(toCx * toCx + toCz * toCz) || 1;
      unstickX = (toCx / toCLen) * 2.4;
      unstickZ = (toCz / toCLen) * 2.4;
    }
    const vx = sh2 * fwdSpeed + ch2 * latSpeed + bumpPushX + unstickX;
    const vz = -ch2 * fwdSpeed + sh2 * latSpeed + bumpPushZ + unstickZ;
    must(world.set(hero, og.Transform, {
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, 3.141592653589793 - r.heading),
    }));
    must(world.set(hero, og.Velocity, {
      linear: { x: vx, y: vel3.linear.y, z: vz },
      angular: { x: 0, y: 0, z: 0 },
    }));
    // Keep og.Vehicle active for 4-wheel suspension raycasts, ground height & front-wheel visuals.
    must(world.set(hero, og.Vehicle, {
      throttle,
      steer: steerIn * 0.4,
      brake,
      grip: 0.02,
      handbrake: 0,
      maxSpeed: wallCap,
      engineForce: 1,
    }));
    speedMps = Math.abs(fwdSpeed);
    playerHeadingDeg = r.heading * (180 / 3.141592653589793);

    // Subtle dynamic FOV punch in 3D chase view when boosting.
    if (kitView === "third-person-3d") {
      const cam = must(world.resource(og.Camera));
      const targetFov = isBoost ? 64 : 56;
      cam.fov = cam.fov + (targetFov - cam.fov) * Math.min(1, dt * 8);
    }
  } else {
    const vel = must(world.get(hero, og.Velocity)).linear;
    const sh = math.sin(r.heading);
    const ch = math.cos(r.heading);
    let fwdSpeed = vel.x * sh + vel.y * ch;
    let latSpeed = vel.x * ch - vel.y * sh;
    const isBoost = r.boostTicks > 0;
    const baseMax = isBoost ? BOOST_MAX_SPEED : BASE_MAX_SPEED;
    const maxSpd =
      offTrack > 0 || wallContact
        ? Math.max(9.0, baseMax * (1 - offTrack * 0.60 - (wallContact ? 0.25 : 0)))
        : baseMax;
    const accel = isBoost ? 32 : 19;

    if (r.ended === 0 && r.countdownTicks > 0) {
      fwdSpeed = 0;
      latSpeed = 0;
    } else if (!racing) {
      fwdSpeed *= Math.max(0, 1 - 4.5 * dt);
    } else {
      if (throttleIn > 0.05) {
        fwdSpeed += throttleIn * accel * dt;
      } else if (throttleIn < -0.05) {
        fwdSpeed += throttleIn * (fwdSpeed > 0.5 ? 26 : 12) * dt;
      }
      if (isBoost && fwdSpeed < maxSpd) {
        fwdSpeed = Math.min(maxSpd, fwdSpeed + 22 * dt);
      }
      // Genuine wall-scrape / off-track slowdown (no rail autopilot!).
      const drag = 0.52 + offTrack * 2.6 + (wallContact ? 2.4 : 0);
      fwdSpeed *= Math.max(0, 1 - drag * dt);
    }
    fwdSpeed = clamp(fwdSpeed, -9, maxSpd);

    const steerScale = clamp(Math.abs(fwdSpeed) / 6.5, 0, 1) * (fwdSpeed >= -0.1 ? 1 : -1);
    const turnRate = (drifting ? 3.25 : 2.55) / (1 + 0.010 * Math.abs(fwdSpeed));
    r.heading += steerIn * turnRate * steerScale * dt;

    latSpeed *= Math.max(0, 1 - (drifting ? 3.2 : 9.5) * dt);
    const sh2 = math.sin(r.heading);
    const ch2 = math.cos(r.heading);
    let unstick2X = 0;
    let unstick2Y = 0;
    if (wallContact) {
      const toCx = trackSample.position.x - heroPos.x;
      const toCy = trackSample.position.y - heroPos.y;
      const toCLen = math.sqrt(toCx * toCx + toCy * toCy) || 1;
      unstick2X = (toCx / toCLen) * 2.4;
      unstick2Y = (toCy / toCLen) * 2.4;
    }
    const vx = sh2 * fwdSpeed + ch2 * latSpeed + bumpPushX + unstick2X;
    const vy = ch2 * fwdSpeed - sh2 * latSpeed + bumpPushY + unstick2Y;
    must(world.set(hero, og.Velocity, { linear: { x: vx, y: vy, z: 0 } }));

    const body = world.find("kit-player/body");
    if (body !== null) {
      must(world.set(body, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, -r.heading),
      }));
    }
    speedMps = Math.abs(fwdSpeed);
    playerHeadingDeg = r.heading * (180 / 3.141592653589793);

    // Subtle dynamic camera height zoom punch in 2D when boosting.
    const cam = must(world.resource(og.Camera));
    const targetH = isBoost ? 26.5 : 24.0;
    cam.height = cam.height + (targetH - cam.height) * Math.min(1, dt * 8);
  }
  r.speed = speedMps;

  // Wall scrape feedback (sparks + sound + shake) when grinding barrier/curb shoulder.
  if (racing && (wallContact || offTrack > 0.45) && speedMps > 4.5 && r.scrapeCool === 0) {
    r.scrapeCool = 18;
    r.wallScrapes++;
    playSfx(world, "hit", { pitch: 0.72, gain: 0.52 });
    spawnVfx(world, "hit-spark", heroPos, {
      scale: 0.85,
      tint: { r: 1.0, g: 0.72, b: 0.2 },
    });
    og.camera.shake(world, 0.08);
    og.assert.reachable("wall slowed");
  }

  // Advance AI Rival PathFollowers (held during countdown and after race end).
  const r1 = advanceRival(world, rival1, "rival-line-1", r.rival1LastDist, r.rival1Total, racing);
  const r2 = advanceRival(world, rival2, "rival-line-2", r.rival2LastDist, r.rival2Total, racing);
  r.rival1LastDist = r1.dist;
  r.rival1Total = r1.total;
  r.rival2LastDist = r2.dist;
  r.rival2Total = r2.total;
  if (r.rival1Total > -RIVAL1_START_OFFSET + 2.0) {
    r.rivalMoved = 1;
    og.assert.reachable("rival pathed");
  }

  // Ordered checkpoint sensor progression: cp-1 -> cp-2 -> cp-3 -> cp-0 (lap finish).
  if (racing) {
    const targetCpIdx = r.nextCp % 4; // 1 -> cp-1, 2 -> cp-2, 3 -> cp-3, 4 -> cp-0
    const cpEntity = world.find(`cp-${targetCpIdx}`);
    if (cpEntity !== null) {
      const occ = must(og.physics.sensorContents(world, cpEntity));
      if (hasEntity(occ, hero)) {
        r.checkpoints++;
        if (r.nextCp < 4) {
          r.sectorIndex = r.nextCp;
          r.nextCp++;
          playSfx(world, "coin", { combo: r.sectorIndex, gain: 0.9 });
          spawnVfx(world, "pickup-burst", heroPos, {
            scale: 1.0,
            tint: { r: 0.98, g: 0.78, b: 0.2 },
          });
          og.assert.reachable("checkpoint passed");
        } else {
          // Crossed Start/Finish after all 3 sector checkpoints -> Lap completed!
          r.lastLapTime = r.lapTime;
          const prevBestLap = r.bestLapTime;
          const savedLap = saveBestScore(
            world,
            Number(r.lapTime.toFixed(2)),
            prevBestLap,
            BEST_LAP_KEY,
            { lowerIsBetter: true },
          );
          if (savedLap.isNewBest) {
            r.bestLapTime = savedLap.best;
            r.freshBest = 1;
          } else {
            r.freshBest = 0;
          }
          playSfx(world, "beacon", { pitch: r.lap === TOTAL_LAPS ? 1.2 : 1.05, gain: 1.0 });
          spawnVfx(world, "burst-ring", heroPos, {
            scale: 1.75,
            tint: { r: 1.0, g: 0.85, b: 0.22 },
          });
          og.assert.reachable("lap completed");

          if (r.lap < TOTAL_LAPS) {
            r.lap++;
            r.nextCp = 1;
            r.lapTime = 0;
            r.sectorIndex = 0;
            r.bannerKind = 2;
            r.bannerAt++;
            r.bannerTicks = 100;
          } else {
            // Final lap complete -> Race finished!
            r.ended = 1;
            const finalRank =
              1 +
              (r1.progress >= TOTAL_LAPS ? 1 : 0) +
              (r2.progress >= TOTAL_LAPS ? 1 : 0);
            r.finishRank = finalRank;
            r.rank = finalRank;
            r.bannerKind = 3;
            r.bannerAt++;
            r.bannerTicks = 180;
            const won = finalRank <= 2; // 1st Victory or 2nd Podium wins; 3rd/Last loses!
            r.won = won ? 1 : 0;
            og.assert.reachable("race finished");

            const raceTimeRounded = Number(r.raceTime.toFixed(2));
            const savedRace = saveBestScore(
              world,
              raceTimeRounded,
              r.bestRaceTime,
              BEST_TIME_KEY,
              { lowerIsBetter: true },
            );
            r.bestRaceTime = savedRace.best;

            playSfx(world, won ? "win" : "lose", {
              pitch: finalRank === 1 ? 1.06 : finalRank === 2 ? 0.96 : 0.9,
              gain: 1.0,
            });

            const grade = finalRank === 1 ? "S" : finalRank === 2 ? "A" : "C";
            const score = Math.max(
              100,
              Math.round((4 - finalRank) * 1000 - r.raceTime * 10 + r.boosts * 50 + r.driftBonusScore),
            );
            const title =
              finalRank === 1
                ? "kit.racing.victory"
                : finalRank === 2
                  ? "kit.racing.podium"
                  : "kit.racing.defeat";
            finishKitRun(world, {
              won,
              title,
              grade,
              score,
              best: score,
              stats: [
                { id: "rank", name: "kit.racing.stat.rank", value: finalRank, best: finalRank === 1 },
                { id: "time", name: "kit.racing.stat.time", value: raceTimeRounded, best: savedRace.isNewBest, decimals: 2 },
                { id: "bestLap", name: "kit.racing.stat.bestLap", value: Number(r.bestLapTime.toFixed(2)), best: r.freshBest > 0, decimals: 2 },
                { id: "bestRace", name: "kit.racing.stat.bestRace", value: Number(r.bestRaceTime.toFixed(2)), best: savedRace.isNewBest, decimals: 2 },
                { id: "boosts", name: "kit.racing.stat.boosts", value: r.boosts, best: false },
                { id: "driftBoosts", name: "kit.racing.stat.driftBoosts", value: r.driftBoosts, best: r.driftBoosts > 0 },
              ],
            });
          }
        }
      }
    }
  }

  // Continuous track progress & live race ranking via og.path.nearest.
  r.playerProgress = r.ended ? TOTAL_LAPS : computeProgress(r.lap, r.nextCp, nearest.t);
  if (!r.ended) {
    r.rank =
      1 +
      (r1.progress > r.playerProgress ? 1 : 0) +
      (r2.progress > r.playerProgress ? 1 : 0);
  }

  // Telemetry values (arcade km/h scaled cleanly from m/s, 6-speed auto display).
  const speedKmh = Math.round(speedMps * 4.8);
  const gearNum = clamp(Math.floor(speedKmh / 30) + 1, 1, 6);
  const gearFloor = (gearNum - 1) * 30;
  const gearFrac = clamp((speedKmh - gearFloor) / 30, 0, 1);
  const gridRev = r.countdownTicks > 0 && rawThrottle > 0.1 ? rawThrottle * 4800 : 0;
  const rpm = Math.round(1400 + gearFrac * 6800 + gridRev + (r.boostTicks > 0 ? 700 : 0));
  const rpmMax = 9000;
  const redline = 7600;
  const lights = clamp((rpm - 4800) / (redline - 4800), 0, 1);

  // Speed/RPM-pitched deterministic engine hum pulse (presentation-only).
  if (r.ended === 0 && (speedMps > 1.5 || rawThrottle > 0.15)) {
    if (r.engineCool === 0) {
      const rpmNorm = clamp((rpm - 1200) / (rpmMax - 1200), 0, 1);
      playSfx(world, "engine", {
        pitch: 0.68 + rpmNorm * 1.15,
        gain: r.boostTicks > 0 ? 0.42 : 0.28,
      });
      r.engineCool = Math.max(5, Math.round(11 - rpmNorm * 5));
    } else {
      r.engineCool--;
    }
  }

  const chargeFrac =
    boostAb.charges >= boostAb.maxCharges
      ? 1
      : (boostAb.charges + boostAb.rechargedTicks / Math.max(1, boostAb.rechargeTicks)) /
        Math.max(1, boostAb.maxCharges);
  const boostCooldownLeft =
    boostAb.charges < boostAb.maxCharges
      ? Math.max(0, boostAb.rechargeTicks - boostAb.rechargedTicks) / 60
      : 0;

  const pX3 = heroPos.x;
  const pZ3 = IS_2D ? -heroPos.y : heroPos.z;
  const pMap = toMapPoint(pX3, pZ3);
  const r1Map = toMapPoint(r1.x, r1.z);
  const r2Map = toMapPoint(r2.x, r2.z);

  const cars: TrackMapCar[] = [
    { id: "rival-1", x: r1Map.x, y: r1Map.y, heading: r1.headingDeg, color: "#eb2e38", player: false, nameKey: "kit.racing.driver.rival1" },
    { id: "rival-2", x: r2Map.x, y: r2Map.y, heading: r2.headingDeg, color: "#f5ad1a", player: false, nameKey: "kit.racing.driver.rival2" },
    { id: "player", x: pMap.x, y: pMap.y, heading: playerHeadingDeg, color: "#1ab8f5", player: true, nameKey: "kit.racing.driver.player" },
  ];

  // Live gap split: ahead of closest rival when 1st (-Xs), or behind leader (+Xs).
  const bestRivalProgress = Math.max(r1.progress, r2.progress);
  const leaderProgress = Math.max(r.playerProgress, bestRivalProgress);
  const aheadSec = Math.max(0, (r.playerProgress - bestRivalProgress) * (CIRCUIT_LENGTH_M / 22));
  const behindSec = Math.max(0, (leaderProgress - r.playerProgress) * (CIRCUIT_LENGTH_M / 22));
  const splitStr = r.rank === 1 ? formatGap(aheadSec, true) : formatGap(behindSec, false);

  const bannerKind =
    r.bannerKind === 5 ? "countdown"
      : r.bannerKind === 1 ? "go"
      : r.bannerKind === 2 ? "finalLap"
      : r.bannerKind === 3 ? "finish"
      : r.bannerKind === 4 ? "call"
      : "none";

  const lapFrac = r.playerProgress <= 0 ? 0 : r.playerProgress - Math.floor(Math.max(0, r.playerProgress - 0.0001));
  const shouldSyncHud =
    r.hudTick % 6 === 0 ||
    r.ended !== 0 ||
    r.bannerTicks === COUNTDOWN_STEP_TICKS + 4 ||
    r.bannerTicks === 55 ||
    r.bannerTicks === 1;
  r.hudTick++;
  if (!shouldSyncHud) return;

  must(racingHud(world).set({
    lap: r.lap,
    laps: TOTAL_LAPS,
    position: r.rank,
    racers: RACER_COUNT,
    gained: r.startRank - r.rank,
    current: formatRaceTime(r.lapTime) || "0:00.00",
    best: formatRaceTime(r.bestLapTime),
    last: formatRaceTime(r.lastLapTime),
    sectorIndex: r.sectorIndex,
    split: splitStr,
    splitState: r.rank === 1 ? "ahead" : "behind",
    freshBest: r.freshBest > 0,
    finalLap: r.lap === TOTAL_LAPS,
    speedKmh,
    gear: String(gearNum),
    rpm: clamp(rpm, 1000, rpmMax),
    rpmMax,
    redline,
    lights,
    boosting: r.boostTicks > 0,
    drifting: activeDrift,
    driftCharge: r.driftCharge,
    bonusPoints: r.bonusKind === 2 ? "+500" : r.bonusKind === 1 ? "+250" : "",
    bonusDetailKey: r.bonusKind === 2 ? "kit.racing.superDrift" : r.bonusKind === 1 ? "kit.racing.miniTurbo" : "",
    bonusAt: r.bonusAt,
    boostValue: Math.round(chargeFrac * 100),
    boostMax: 100,
    boostCharges: boostAb.charges,
    boostMaxCharges: boostAb.maxCharges,
    boostCooldownLeft,
    boostCooldownMax: boostAb.rechargeTicks / 60,
    boostKey: og.input.glyph(world, "kit.boost")?.text ?? "Space",
    bannerKind,
    countdownFigure: r.countdownFigure,
    bannerKey: r.bannerKind === 4 ? "kit.racing.padBoost" : "",
    bannerDetailKind: r.bannerKind === 2 ? "lap" : "",
    bannerAt: r.bannerAt,
    bannerPlace: r.finishRank,
    drivenPath: buildDrivenMapPath(lapFrac),
    cars,
  }));
});

export const kit = {
  resources: [Run],
  systems: [...og.systems.cameras, KitFraming, ...og.systems.abilities, Drive],
  commands: {},
  start(world: World) {
    must(og.input.defineAction(world, {
      name: "kit.drive",
      label: "Drive",
      kind: "axis2",
      bindings: [
        { up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" },
        { up: "ArrowUp", down: "ArrowDown", left: "ArrowLeft", right: "ArrowRight" },
        { control: "pad.leftXY" },
        { control: "pad.dpad" },
      ],
    }));
    must(og.input.defineAction(world, {
      name: "kit.boost",
      label: "Turbo Boost",
      kind: "button",
      bufferTicks: 8,
      bindings: [
        { control: "Space" },
        { control: "ShiftLeft" },
        { control: "pad.a" },
        { control: "pad.rightTrigger" },
      ],
    }));
    must(og.input.defineAction(world, {
      name: "kit.drift",
      label: "Drift",
      kind: "button",
      bindings: [
        { control: "KeyC" },
        { control: "KeyE" },
        { control: "ShiftRight" },
        { control: "pad.b" },
      ],
    }));

    racingHud(world);
    const r = must(world.resource(Run));
    const hero = world.find("kit-player")!;

    // Attach view-appropriate racing camera.
    const camera = must(world.resource(og.Camera));
    if (kitView === "top-down-2d") {
      camera.orthographic = true;
      camera.height = 24;
      camera.position = { x: -24.4, y: -5.6, z: 20 };
      camera.lookAt({ x: -24.4, y: -5.6, z: 0 });
      camera.background = { r: 0.19, g: 0.46, b: 0.23 };
      must(world.insert(hero, og.Follow2D, {
        smoothTime: 0.12,
        smoothTimeY: 0.12,
        lookAhead: 0.25,
        lookAheadMax: { x: 3.0, y: 3.0 },
      }));
    } else if (kitView === "isometric-2.5d") {
      camera.orthographic = false;
      camera.fov = 30;
      camera.background = { r: 0.44, g: 0.68, b: 0.90 };
      must(world.insert(hero, og.FollowCamera, {
        offset: { x: 0, y: 24, z: 22 },
        lookOffset: { x: 0, y: 0.4, z: 0 },
        followRotation: false,
        smoothTime: 0.14,
        collide: false,
      }));
    } else {
      camera.orthographic = false;
      camera.fov = 56;
      camera.background = { r: 0.44, g: 0.68, b: 0.90 };
      must(world.insert(hero, og.FollowCamera, {
        offset: { x: 0, y: 4.1, z: 8.4 },
        lookOffset: { x: 0, y: 0.9, z: 0 },
        followRotation: true,
        smoothTime: 0.14,
        collide: false,
      }));
    }

    // Spawn Turbo Boost og.Ability child on player (owner defaults to Parent -> kit-player).
    const boost = must(world.spawn({ name: "kit-boost", parent: hero, bare: true }));
    must(world.insert(boost, og.Ability, {
      action: "kit.boost",
      maxCharges: 2,
      charges: 2,
      rechargeTicks: BOOST_RECHARGE_TICKS,
      lockTicks: BOOST_LOCK_TICKS,
    }));

    // Bind AI rivals to their authored closed-loop track splines (paused until countdown GO).
    const r1 = world.find("rival-1");
    if (r1 !== null) {
      const p1 = must(og.path.find(world, "rival-line-1"));
      const len1 = must(og.path.length(world, p1));
      const start1 = Math.max(0, len1 - RIVAL1_START_OFFSET);
      r.rival1LastDist = start1;
      r.rival1Total = -RIVAL1_START_OFFSET;
      must(world.set(r1, og.PathFollower, {
        path: p1,
        speed: RIVAL1_SPEED,
        distance: start1,
        loop: true,
        align: !IS_2D,
        playing: false,
      }));
    }
    const r2 = world.find("rival-2");
    if (r2 !== null) {
      const p2 = must(og.path.find(world, "rival-line-2"));
      const len2 = must(og.path.length(world, p2));
      const start2 = Math.max(0, len2 - RIVAL2_START_OFFSET);
      r.rival2LastDist = start2;
      r.rival2Total = -RIVAL2_START_OFFSET;
      must(world.set(r2, og.PathFollower, {
        path: p2,
        speed: RIVAL2_SPEED,
        distance: start2,
        loop: true,
        align: !IS_2D,
        playing: false,
      }));
    }
  },
  facts(world: World) {
    const r = must(world.resource(Run));
    const hero = world.find("kit-player");
    const hp = hero !== null ? position(world, hero) : { x: 0, y: 0, z: 0 };
    const boost = world.find("kit-boost");
    const ab = boost !== null ? world.get(boost, og.Ability) : null;
    return {
      countdownTicks: r.countdownTicks,
      lap: r.lap,
      nextCp: r.nextCp,
      checkpoints: r.checkpoints,
      boosts: r.boosts,
      boostCharges: ab?.ok ? ab.value.charges : 0,
      boostRecharges: r.boostRecharges,
      padHits: r.padHits,
      driftBoosts: r.driftBoosts,
      driftCharge: Math.round(r.driftCharge * 100),
      rivalBumps: r.rivalBumps,
      wallScrapes: r.wallScrapes,
      accelerated: r.accelerated,
      steered: r.steered,
      rivalMoved: r.rivalMoved,
      rival1Total: Math.floor(r.rival1Total),
      rank: r.rank,
      finishRank: r.finishRank,
      ended: r.ended,
      won: r.won,
      bestRaceTime: Math.round(r.bestRaceTime * 100) / 100,
      speed: Math.floor(r.speed),
      x: Math.round(hp.x * 10) / 10,
      y: Math.round(hp.y * 10) / 10,
      z: Math.round(hp.z * 10) / 10,
    };
  },
};
