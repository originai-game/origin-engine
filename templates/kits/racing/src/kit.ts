import { og, math, defineResource, defineSystem, f32, u32, type Entity, type World } from "@origingame/engine";
import { clamp, must, position, sound } from "./kit-support.ts";
import { finishKitRun } from "./kit-outcome.ts";
import { ShellAction } from "./shell-state.ts";
import { KitFraming } from "./kit-framing.ts";
import { kitForm, kitView } from "./kit-config.ts";
import { formatGap, formatRaceTime, RACER_COUNT, toMapPoint, TOTAL_LAPS } from "./track.ts";
import { racingHud, type TrackMapCar } from "./hud-state.ts";

const IS_2D = kitForm === "2d";
const BASE_MAX_SPEED = 26;
const BOOST_MAX_SPEED = 38;
const BASE_ENGINE_FORCE = 1150;
const BOOST_ENGINE_FORCE = 2200;
const BOOST_ABILITY_TICKS = 54;
const BOOST_PAD_TICKS = 48;
const BOOST_RECHARGE_TICKS = 150;
const BOOST_LOCK_TICKS = 45;
const RIVAL1_START_OFFSET = 4.4;
const RIVAL2_START_OFFSET = 8.0;
const RIVAL1_SPEED = 19.5;
const RIVAL2_SPEED = 17.8;

const Run = defineResource("RaceRun", {
  started: u32(),
  lap: u32(1),
  nextCp: u32(1),
  checkpoints: u32(),
  boosts: u32(),
  boostRecharges: u32(),
  lastCharges: u32(2),
  padHits: u32(),
  accelerated: u32(),
  steered: u32(),
  rivalMoved: u32(),
  ended: u32(),
  rank: u32(2),
  startRank: u32(2),
  finishRank: u32(),
  raceTime: f32(),
  lapTime: f32(),
  lastLapTime: f32(),
  bestLapTime: f32(),
  freshBest: u32(),
  sectorIndex: u32(),
  sectorDelta: f32(),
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
  bannerKind: u32(1), // 0 none, 1 go, 2 finalLap, 3 finish, 4 padBoost
  bannerAt: u32(1),
  bannerTicks: u32(90),
});

function hasEntity(list: readonly Entity[], target: Entity): boolean {
  for (let i = 0; i < list.length; i++) {
    if (list[i] === target) return true;
  }
  return false;
}

function forwardXZFromQuat(q: { x: number; y: number; z: number; w: number }): { x: number; z: number } {
  const x = 2 * (q.x * q.z + q.w * q.y);
  const z = 1 - 2 * (q.x * q.x + q.y * q.y);
  const len = math.sqrt(x * x + z * z) || 1;
  return { x: x / len, z: z / len };
}

function computeProgress(lap: number, nextCp: number, nearestT: number): number {
  // On the launch grid just behind cp-0, nearestT wraps near 0.95 -> map to negative pre-start progress.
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
    return { dist: prevDist, total: prevTotal, progress: 0, x: -12, z: 4, headingDeg: 0 };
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
  writes: [Run, ShellAction, og.Vehicle, og.Velocity, og.Transform, og.PathFollower, og.Ability, og.FollowCamera, og.Camera],
}, (_q, time, world) => {
  const r = must(world.resource(Run));
  const hero = world.find("kit-player");
  if (hero === null) return;

  const dt = time.scaledDt;
  const active = r.ended === 0;
  const boostEntity = world.find("kit-boost")!;

  // Track turbo boost Ability usage and charge recovery.
  for (const ev of world.events(og.AbilityUsed)) {
    if (ev.ability === boostEntity && active) {
      r.boostTicks = Math.max(r.boostTicks, BOOST_ABILITY_TICKS);
      r.boosts++;
      sound(world);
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
  // Map circular axis2 input to square so W+D gives full throttle and full steering simultaneously.
  const rawDrive = og.input.actionVector(world, "kit.drive");
  const maxAxis = Math.max(Math.abs(rawDrive.x), Math.abs(rawDrive.y));
  const diagScale = maxAxis > 0.01 ? math.sqrt(rawDrive.x * rawDrive.x + rawDrive.y * rawDrive.y) / maxAxis : 1;
  const drifting = og.input.actionValue(world, "kit.drift") > 0.5;
  const throttleIn = active ? clamp(rawDrive.y * diagScale, -1, 1) : 0;
  const steerIn = active ? clamp(rawDrive.x * diagScale, -1, 1) : 0;
  if (active && throttleIn > 0.2) {
    r.accelerated = 1;
    og.assert.reachable("kart accelerated");
  }
  if (active && Math.abs(steerIn) > 0.2) {
    r.steered = 1;
    og.assert.reachable("kart steered");
  }

  // Advance timers & pad cooldowns.
  if (active && dt > 0) {
    r.raceTime += dt;
    r.lapTime += dt;
  }
  if (r.boostTicks > 0) r.boostTicks--;
  if (r.padCool0 > 0) r.padCool0--;
  if (r.padCool1 > 0) r.padCool1--;
  if (r.bannerTicks > 0) {
    r.bannerTicks--;
    if (r.bannerTicks === 0 && r.ended === 0) r.bannerKind = 0;
  }

  // Detect boost pad sensor overlaps via og.physics.sensorContents.
  if (active) {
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
        sound(world);
        og.camera.shake(world, 0.12);
        og.assert.reachable("boost pad triggered");
      }
    }
  }

  // Compute nearest centerline point for smooth arcade curb/guardrail banking & progress tracking.
  const heroPos = position(world, hero);
  const centerPath = must(og.path.find(world, "center-line"));
  const nearest = must(og.path.nearest(world, centerPath, heroPos));
  const trackSample = must(og.path.sample(world, centerPath, nearest.t));
  const curbExcess = active ? clamp((nearest.distance - 2.65) / 0.85, 0, 1) : 0;

  // Apply vehicle physics (3D/2.5D: og.Vehicle; 2D: deterministic arcade kart on Rapier2D dynamic body).
  let speedMps = 0;
  let playerHeadingDeg = 0;
  if (!IS_2D) {
    const veh = must(world.get(hero, og.Vehicle));
    const tr = must(world.get(hero, og.Transform));
    const vel3 = must(world.get(hero, og.Velocity));
    const fwd = forwardXZFromQuat(tr.quaternion);
    const curSpeed = veh.speed;
    const isBoost = r.boostTicks > 0;
    let throttle = 0;
    let brake = 0;
    if (!active) {
      brake = 0.8;
    } else if (throttleIn >= 0) {
      throttle = isBoost ? Math.max(throttleIn, 0.85) : throttleIn;
    } else if (curSpeed > 1.2) {
      brake = -throttleIn;
    } else {
      throttle = throttleIn * 0.6;
    }

    // Smooth arcade guardrail glide when riding the outer/inner curbs so karts never wedge nose-first.
    let effectiveSteer = steerIn;
    const effectiveGrip = 2.5 * (1 - curbExcess * 0.4);
    if (curbExcess > 0) {
      const toCx = trackSample.position.x - heroPos.x;
      const toCz = trackSample.position.z - heroPos.z;
      const toCLen = math.sqrt(toCx * toCx + toCz * toCz) || 1;
      const wantX = trackSample.tangent.x + (toCx / toCLen) * 0.55;
      const wantZ = trackSample.tangent.z + (toCz / toCLen) * 0.55;
      const wantLen = math.sqrt(wantX * wantX + wantZ * wantZ) || 1;
      const wx = wantX / wantLen;
      const wz = wantZ / wantLen;
      // Positive cross => desired direction is to the right of forward (+Z with +Y up).
      const cross = fwd.x * wz - fwd.z * wx;
      const dot = fwd.x * wx + fwd.z * wz;
      const turnDir = dot < 0 ? (cross >= 0 ? 1 : -1) : cross;
      const assist = clamp(turnDir * 2.4, -1, 1);
      effectiveSteer = clamp(steerIn * (1 - curbExcess * 0.85) + assist * curbExcess, -1, 1);
      const blend = Math.min(1, curbExcess * dt * 12);
      const targetYawRate = clamp(-turnDir * 5.0, -3.5, 3.5);
      const nextAngY = vel3.angular.y + (targetYawRate - vel3.angular.y) * blend;
      const curHoriz = math.sqrt(vel3.linear.x * vel3.linear.x + vel3.linear.z * vel3.linear.z);
      const glideSpeed = throttle > 0.1 ? Math.max(curHoriz, 16) : curHoriz;
      const nextVx = vel3.linear.x + (wx * glideSpeed - vel3.linear.x) * (blend * 0.7);
      const nextVz = vel3.linear.z + (wz * glideSpeed - vel3.linear.z) * (blend * 0.7);
      must(world.set(hero, og.Velocity, {
        linear: { x: nextVx, y: vel3.linear.y, z: nextVz },
        angular: { x: 0, y: nextAngY, z: 0 },
      }));
    }

    must(world.set(hero, og.Vehicle, {
      throttle,
      steer: effectiveSteer,
      brake,
      grip: effectiveGrip,
      handbrake: active && drifting ? 0.72 : 0,
      maxSpeed: isBoost ? BOOST_MAX_SPEED : BASE_MAX_SPEED,
      engineForce: isBoost ? BOOST_ENGINE_FORCE : BASE_ENGINE_FORCE,
    }));
    if (active && isBoost && curSpeed < BOOST_MAX_SPEED) {
      must(og.physics.applyForce(world, hero, { x: fwd.x * 6500, y: 0, z: fwd.z * 6500 }));
    }
    speedMps = Math.abs(curSpeed);
    playerHeadingDeg = math.atan2(fwd.x, -fwd.z) * (180 / 3.141592653589793);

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
    const maxSpd = isBoost ? BOOST_MAX_SPEED : BASE_MAX_SPEED;
    const accel = isBoost ? 28 : 16;

    if (!active) {
      fwdSpeed *= Math.max(0, 1 - 4.5 * dt);
    } else {
      if (throttleIn > 0.05) {
        fwdSpeed += throttleIn * accel * dt;
      } else if (throttleIn < -0.05) {
        fwdSpeed += throttleIn * (fwdSpeed > 0.5 ? 26 : 12) * dt;
      }
      if (isBoost && fwdSpeed < maxSpd) {
        fwdSpeed = Math.min(maxSpd, fwdSpeed + 19 * dt);
      }
      fwdSpeed *= Math.max(0, 1 - 0.52 * dt);
    }
    fwdSpeed = clamp(fwdSpeed, -9, maxSpd);

    const steerScale = clamp(Math.abs(fwdSpeed) / 7.0, 0, 1) * (fwdSpeed >= -0.1 ? 1 : -1);
    const turnRate = (drifting ? 2.15 : 1.52) / (1 + 0.02 * Math.abs(fwdSpeed));
    r.heading += steerIn * turnRate * steerScale * dt;

    // Smooth arcade guardrail banking when brushing the outer/inner curbs in 2D.
    if (curbExcess > 0 && fwdSpeed > 1.0) {
      const toCx = trackSample.position.x - heroPos.x;
      const toCy = trackSample.position.y - heroPos.y;
      const toCLen = math.sqrt(toCx * toCx + toCy * toCy) || 1;
      const wantX = trackSample.tangent.x + (toCx / toCLen) * 0.42;
      const wantY = trackSample.tangent.y + (toCy / toCLen) * 0.42;
      const targetHeading = math.atan2(wantX, wantY);
      let diff = targetHeading - r.heading;
      while (diff > 3.141592653589793) diff -= 6.283185307179586;
      while (diff < -3.141592653589793) diff += 6.283185307179586;
      r.heading += clamp(diff, -0.9, 0.9) * curbExcess * Math.min(1, dt * 6.5);
    }

    latSpeed *= Math.max(0, 1 - (drifting ? 3.0 : 9.5) * dt);
    const sh2 = math.sin(r.heading);
    const ch2 = math.cos(r.heading);
    const vx = sh2 * fwdSpeed + ch2 * latSpeed;
    const vy = ch2 * fwdSpeed - sh2 * latSpeed;
    must(world.set(hero, og.Velocity, { linear: { x: vx, y: vy, z: 0 } }));

    const body = world.find("kit-player/body");
    if (body !== null) {
      must(world.set(body, og.Transform, {
        quaternion: og.transform.fromAxisAngle({ x: 0, y: 0, z: 1 }, -r.heading),
      }));
    }
    speedMps = Math.abs(fwdSpeed);
    playerHeadingDeg = r.heading * (180 / 3.141592653589793);
  }
  r.speed = speedMps;

  // Advance AI Rival PathFollowers.
  const rival1 = world.find("rival-1");
  const rival2 = world.find("rival-2");
  const r1 = advanceRival(world, rival1, "rival-line-1", r.rival1LastDist, r.rival1Total, active);
  const r2 = advanceRival(world, rival2, "rival-line-2", r.rival2LastDist, r.rival2Total, active);
  r.rival1LastDist = r1.dist;
  r.rival1Total = r1.total;
  r.rival2LastDist = r2.dist;
  r.rival2Total = r2.total;
  if (r.rival1Total > -RIVAL1_START_OFFSET + 2.0) {
    r.rivalMoved = 1;
    og.assert.reachable("rival pathed");
  }

  // Ordered checkpoint sensor progression: cp-1 -> cp-2 -> cp-3 -> cp-0 (lap finish).
  if (active) {
    const targetCpIdx = r.nextCp % 4; // 1 -> cp-1, 2 -> cp-2, 3 -> cp-3, 4 -> cp-0
    const cpEntity = world.find(`cp-${targetCpIdx}`);
    if (cpEntity !== null) {
      const occ = must(og.physics.sensorContents(world, cpEntity));
      if (hasEntity(occ, hero)) {
        r.checkpoints++;
        sound(world);
        if (r.nextCp < 4) {
          r.sectorIndex = r.nextCp;
          r.nextCp++;
          og.assert.reachable("checkpoint passed");
        } else {
          // Crossed Start/Finish after all 3 sector checkpoints -> Lap completed!
          r.lastLapTime = r.lapTime;
          if (r.bestLapTime <= 0 || r.lapTime < r.bestLapTime) {
            r.bestLapTime = r.lapTime;
            r.freshBest = 1;
          } else {
            r.freshBest = 0;
          }
          og.assert.reachable("lap completed");
          if (r.lap < TOTAL_LAPS) {
            r.lap++;
            r.nextCp = 1;
            r.lapTime = 0;
            r.sectorIndex = 0;
            r.bannerKind = 2;
            r.bannerAt++;
            r.bannerTicks = 110;
          } else {
            // Final lap complete -> Race finished!
            r.ended = 1;
            const finalRank =
              1 +
              (r1.progress > TOTAL_LAPS ? 1 : 0) +
              (r2.progress > TOTAL_LAPS ? 1 : 0);
            r.finishRank = finalRank;
            r.rank = finalRank;
            r.bannerKind = 3;
            r.bannerAt++;
            r.bannerTicks = 180;
            og.assert.reachable("race finished");

            const grade = finalRank === 1 ? "S" : finalRank === 2 ? "A" : "B";
            const score = Math.max(100, Math.round((4 - finalRank) * 1000 - r.raceTime * 10 + r.boosts * 50));
            finishKitRun(world, {
              won: true,
              title: finalRank === 1 ? "kit.racing.victory" : "kit.racing.podium",
              grade,
              score,
              best: score,
              stats: [
                { id: "rank", name: "kit.racing.stat.rank", value: finalRank, best: finalRank === 1 },
                { id: "time", name: "kit.racing.stat.time", value: Number(r.raceTime.toFixed(2)), best: false, decimals: 2 },
                { id: "bestLap", name: "kit.racing.stat.bestLap", value: Number(r.bestLapTime.toFixed(2)), best: true, decimals: 2 },
                { id: "boosts", name: "kit.racing.stat.boosts", value: r.boosts, best: false },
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
  const rpm = Math.round(1400 + gearFrac * 6800 + (r.boostTicks > 0 ? 700 : 0));
  const rpmMax = 9000;
  const redline = 7600;
  const lights = clamp((rpm - 4800) / (redline - 4800), 0, 1);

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

  const leaderProgress = Math.max(r.playerProgress, r1.progress, r2.progress);
  const gapSec = Math.max(0, (leaderProgress - r.playerProgress) * (128 / 22));
  const bannerKind =
    r.bannerKind === 1 ? "go"
      : r.bannerKind === 2 ? "finalLap"
      : r.bannerKind === 3 ? "finish"
      : r.bannerKind === 4 ? "call"
      : "none";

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
    split: r.rank === 1 ? "" : formatGap(gapSec),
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
    boostValue: Math.round(chargeFrac * 100),
    boostMax: 100,
    boostCharges: boostAb.charges,
    boostMaxCharges: boostAb.maxCharges,
    boostCooldownLeft,
    boostCooldownMax: boostAb.rechargeTicks / 60,
    boostKey: og.input.glyph(world, "kit.boost")?.text ?? "Space",
    bannerKind,
    bannerKey: r.bannerKind === 4 ? "kit.racing.padBoost" : "",
    bannerDetailKind: r.bannerKind === 2 ? "lap" : "",
    bannerAt: r.bannerAt,
    bannerPlace: r.finishRank,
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
      camera.position = { x: -15.2, y: -6.2, z: 20 };
      camera.lookAt({ x: -15.2, y: -6.2, z: 0 });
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

    // Bind AI rivals to their authored closed-loop track splines (paused until playing).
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
      lap: r.lap,
      nextCp: r.nextCp,
      checkpoints: r.checkpoints,
      boosts: r.boosts,
      boostCharges: ab?.ok ? ab.value.charges : 0,
      boostRecharges: r.boostRecharges,
      padHits: r.padHits,
      accelerated: r.accelerated,
      steered: r.steered,
      rivalMoved: r.rivalMoved,
      rival1Total: Math.floor(r.rival1Total),
      rank: r.rank,
      finishRank: r.finishRank,
      ended: r.ended,
      speed: Math.floor(r.speed),
      x: Math.round(hp.x * 10) / 10,
      y: Math.round(hp.y * 10) / 10,
      z: Math.round(hp.z * 10) / 10,
    };
  },
};
