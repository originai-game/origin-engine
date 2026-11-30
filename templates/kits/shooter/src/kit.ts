import { og, math, defineComponent, defineResource, defineSystem, f32, u32 } from "@origingame/engine";
import type { World, Entity } from "@origingame/engine";
import { must, setup, position, clamp, held, pressed, hud, sound } from "./kit-support.ts";
import { shooterHud } from "./hud-state.ts";

// All balance and level composition belong to this project. Change them here.
const SPEED = 6, BULLET_SPEED = 16, TARGETS = 12;
const Run = defineResource("ShooterRun", {
  kills: u32(), breaches: u32(), spawned: u32(), dashTicks: u32(), dashes: u32(),
  magazine: u32(24), reserve: u32(96), reloadTicks: u32(), spawnIn: f32(), ended: u32(),
  aimX: f32(), aimZ: f32(-1), aimDistance: f32(8), aims: u32(), shots: u32(), hitTicks: u32(),
  pointerX: f32(-1), pointerY: f32(-1), pointerAim: u32(),
});
const Bullet = defineComponent("KitBullet", { life: f32(), vx: f32(), vz: f32() });
const Enemy = defineComponent("KitEnemy", { speed: f32() });
function move(world: World, entity: Entity, x: number, z: number) {
  must(world.set(entity, og.Transform, { position: { x, y: 0.45, z } }));
}
const Drive = defineSystem("KitShooter", {
  state: "session", value: "playing", after: ["og.combat", "og.abilities"],
  reads: [og.Input, og.Camera, og.Died, og.AbilityUsed], writes: [Run, Bullet, Enemy, og.Ability, og.AbilityUsed, og.Transform, og.Sprite, og.Health, og.HurtVolume, og.HitVolume, og.Projectile],
}, (_q, time, world) => {
  const r = must(world.resource(Run)), hero = world.find("kit-player")!;
  if (r.ended) return;
  for (const death of world.events(og.Died)) {
    const enemy = world.get(death.entity, Enemy);
    if (!enemy.ok) continue;
    r.kills++; r.hitTicks = 12; must(world.despawn(death.entity)); sound(world);
    og.assert.reachable("a target was shot");
  }
  for (const event of world.events(og.AbilityUsed)) {
    if (event.ability === world.find("kit-dash")) { r.dashTicks = 8; r.dashes++; og.assert.reachable("dash used"); }
  }
  const p = position(world, hero), speed = r.dashTicks ? SPEED * 3 : SPEED;
  if (r.dashTicks) r.dashTicks--;
  move(world, hero, clamp(p.x + (held(world, "right") - held(world, "left")) * speed * time.dt, -9, 9), clamp(p.z + (held(world, "down") - held(world, "up")) * speed * time.dt, -4, 5.5));
  const at = position(world, hero), input = must(world.resource(og.Input));
  let ax = held(world, "aim_right") - held(world, "aim_left"), az = held(world, "aim_down") - held(world, "aim_up");
  if (ax || az) { r.aimDistance = 8; r.pointerAim = 0; }
  else if (input.pointerInside && (r.pointerAim || input.pointer.x !== r.pointerX || input.pointer.y !== r.pointerY)) {
    r.pointerAim = 1;
    // Picking uses the simulation camera and recorded pointer input, not a GPU query.
    const ray = must(world.resource(og.Camera)).screenToRay(input.pointer.x, input.pointer.y);
    if (Math.abs(ray.direction.y) > 0.001) {
      const distance = (at.y - ray.origin.y) / ray.direction.y;
      if (distance > 0) {
        ax = ray.origin.x + ray.direction.x * distance - at.x;
        az = ray.origin.z + ray.direction.z * distance - at.z;
        r.aimDistance = clamp(math.sqrt(ax * ax + az * az), 1, 18);
      }
    }
  }
  r.pointerX = input.pointer.x; r.pointerY = input.pointer.y;
  const length = math.sqrt(ax * ax + az * az);
  if (length > 0.01) {
    ax /= length; az /= length;
    if (Math.abs(ax - r.aimX) + Math.abs(az - r.aimZ) > 0.01) { r.aims++; og.assert.reachable("aim changed"); }
    r.aimX = ax; r.aimZ = az;
  }
  must(world.set(hero, og.Transform, { quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.aimX, -r.aimZ)) }));
  if (r.reloadTicks) {
    r.reloadTicks--;
    if (!r.reloadTicks) { const rounds = Math.min(24 - r.magazine, r.reserve); r.magazine += rounds; r.reserve -= rounds; }
  } else if ((pressed(world, "reload") || !r.magazine) && r.magazine < 24 && r.reserve) r.reloadTicks = 60;
  const fire = world.find("kit-fire")!;
  if ((held(world, "act") || held(world, "fire")) && r.magazine && !r.reloadTicks && og.abilities.ready(world, fire)) {
    must(og.abilities.use(world, fire));
    r.magazine--; r.shots++;
    const shot = must(world.instantiate(must(og.load.gltf(world, "base/kit/shot-model")), {
      position: { x: at.x + r.aimX * 0.7, y: 0.45, z: at.z + r.aimZ * 0.7 },
      quaternion: og.transform.fromAxisAngle({ x: 0, y: 1, z: 0 }, math.atan2(-r.aimX, -r.aimZ)),
    }));
    must(world.insert(shot, Bullet, { life: 1.3, vx: r.aimX * BULLET_SPEED, vz: r.aimZ * BULLET_SPEED }));
    must(world.insert(shot, og.HitVolume, { shape: "sphere", radius: 0.2, team: 1, active: true }));
    must(world.insert(shot, og.Projectile, { damage: 1, shooter: hero, pierce: 1 }));
  }
  r.spawnIn -= time.dt;
  if (r.spawnIn <= 0 && r.spawned < TARGETS) {
    // Three lanes in three waves; the player must reposition, not just hold fire.
    const x = [-5, 0, 5, 0][r.spawned % 4]!;
    const e = world.find(`target-${r.spawned}`)!;
    move(world, e, x, -5.5);
    r.spawned++; r.spawnIn = r.spawned % 4 === 0 ? 3 : 0.8;
  }
  // Named entities avoid retaining JS arrays outside snapshot state.
  for (let i = 0; i < r.spawned; i++) {
    const e = world.find(`target-${i}`); if (e === null) continue;
    const at = position(world, e), speed = must(world.get(e, Enemy)).speed;
    move(world, e, at.x, at.z + speed * time.dt);
    if (at.z > 6) {
      must(world.despawn(e)); r.breaches++;
      const remaining = Math.max(0, must(world.get(hero, og.Health)).value - 1);
      must(world.set(hero, og.Health, { value: remaining }));
      if (!remaining) r.ended = 2;
    }
  }
  if (!r.ended && r.kills + r.breaches === TARGETS) { r.ended = 1; og.assert.reachable("shooter cleared"); }
  const dash = must(world.get(world.find("kit-dash")!, og.Ability));
  const health = must(world.get(hero, og.Health)).value;
  const aimPoint = { x: at.x + r.aimX * r.aimDistance, y: at.y, z: at.z + r.aimZ * r.aimDistance };
  const screen = must(world.resource(og.Camera)).worldToScreen(aimPoint);
  const blips: { id: string; kind: string; x: number; y: number; label: string; pinned: boolean }[] = [];
  let aimed = false;
  for (let i = 0; i < r.spawned; i++) {
    const target = world.find(`target-${i}`); if (target === null) continue;
    const p = position(world, target);
    const dx = p.x - at.x, dz = p.z - at.z;
    if (dx * r.aimX + dz * r.aimZ > 0 && Math.abs(dx * r.aimZ - dz * r.aimX) < 0.6) aimed = true;
    blips.push({ id: `target-${i}`, kind: "foe", x: (p.x + 10) / 20, y: (p.z + 6) / 12, label: `Target ${i + 1}`, pinned: true });
  }
  must(shooterHud(world).set({ combat: { health, healthMax: 3, weapon: "Sector repeater", mode: "auto", magazine: r.magazine, capacity: 24, reserve: r.reserve,
    reloading: r.reloadTicks ? 1 - r.reloadTicks / 60 : -1, spread: held(world, "act") || held(world, "fire") ? 0.2 : 0,
    aimed, hit: r.hitTicks ? "kill" : "none", hitAt: r.kills },
    reticle: { x: screen?.x ?? 0, y: screen?.y ?? 0, visible: screen !== null },
    radar: { centerX: (at.x + 10) / 20, centerY: (at.z + 6) / 12, zoom: 1, heading: math.atan2(r.aimX, -r.aimZ), blips } }));
  if (r.hitTicks) r.hitTicks--;
  must(hud(world).set(r.ended === 1 ? "Sector clear! New game to replay." : r.ended === 2 ? "The line fell. New game to retry." : `Targets ${r.kills}/${TARGETS} · Wave ${Math.min(3, Math.floor(r.spawned / 4) + 1)}/3 · Dash ${dash.charges}/${dash.maxCharges}\nWASD move · Mouse/arrows aim · Click/Space fire · R reload · E dash`));
});
const Bullets = defineSystem("KitBullets", { state: "session", value: "playing", reads: [Bullet], writes: [Bullet, og.Transform] }, (q, time, world) => {
  const remove: Entity[] = [];
  for (const a of q.archetypes()) for (let i = 0; i < a.count; i++) {
    const e = a.entity(i), bullets = a.column(Bullet), life = bullets.life;
    life[i] = life[i]! - time.dt;
    if (life[i]! <= 0) { remove.push(e); continue; }
    const p = position(world, e); move(world, e, p.x + bullets.vx[i]! * time.dt, p.z + bullets.vz[i]! * time.dt);
  }
  for (const e of remove) must(world.despawn(e));
});
export const kit = {
  resources: [Run], systems: [...og.systems.abilities, ...og.systems.combat, Drive, Bullets],
  start(world: World) {
    setup(world);
    shooterHud(world);
    const camera = must(world.resource(og.Camera));
    camera.orthographic = false; camera.fov = 48;
    camera.position = { x: 0, y: 22, z: 11 };
    camera.lookAt({ x: 0, y: 0, z: 0 });
    must(og.input.defineAction(world, { name: "kit.reload", label: "Reload", bindings: [{ control: "KeyR" }] }));
    must(og.input.defineAction(world, { name: "kit.fire", label: "Fire", bindings: [{ control: "mouse.left" }] }));
    for (const [name, control] of [["aim_left", "ArrowLeft"], ["aim_right", "ArrowRight"], ["aim_up", "ArrowUp"], ["aim_down", "ArrowDown"]]) {
      must(og.input.defineAction(world, { name: `kit.${name}`, label: `Aim ${name!.slice(4)}`, bindings: [{ control: control! }] }));
    }
    const hero = world.find("kit-player")!;
    for (const [name, action, recharge, charges] of [["kit-fire", "", 11, 1], ["kit-dash", "kit.interact", 120, 2]] as const) {
      const ability = must(world.spawn({ name, parent: hero, bare: true }));
      must(world.insert(ability, og.Ability, { owner: hero, action, maxCharges: charges, charges, rechargeTicks: recharge, lockTicks: name === "kit-dash" ? 12 : 0 }));
    }
    for (let i = 0; i < TARGETS; i++) must(world.insert(world.find(`target-${i}`)!, Enemy, { speed: 0.65 + Math.floor(i / 4) * 0.25 }));
  },
  commands: {},
  facts(world: World) { const r = must(world.resource(Run)); return { kills: r.kills, spawned: r.spawned, dashes: r.dashes, ended: r.ended, aimX: r.aimX, aimZ: r.aimZ, aims: r.aims, shots: r.shots }; },
};
