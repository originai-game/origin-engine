import { og, defineResource, defineSystem, u32, CHARACTER_JUMPED } from "@origingame/engine";
import type { World } from "@origingame/engine";
import { must, setup, rect, position, held, sound, red } from "./kit-support.ts";
import { kitForm } from "./kit-config.ts";
import { platformerHud } from "./hud-state.ts";

// Ledges, coins, exit and jump forgiveness live in checked scene/prefab content.
const Run = defineResource("PlatformRun", { coins: u32(), ended: u32(), jumps: u32() });
const Play = defineSystem("KitPlatformer", {
  state: "session", value: "playing", reads: [og.Input, og.CharacterEvent], writes: [Run, og.CharacterController, og.Transform, og.Sprite],
}, (_q, _time, world) => {
  const r = must(world.resource(Run)), hero = world.find("kit-player")!;
  must(world.set(hero, og.CharacterController, { move: { x: r.ended ? 0 : (held(world, "right") - held(world, "left")) * 4.8, y: 0, z: 0 }, jump: !r.ended && held(world, "act") > 0 }));
  if (r.ended) return;
  for (const e of world.events(og.CharacterEvent)) {
    if (e.entity === hero && e.kind === CHARACTER_JUMPED) { r.jumps++; sound(world); og.assert.reachable("platformer jumped"); }
  }
  const { x, y } = position(world, hero);
  for (let i = 0; i < 3; i++) {
    const coin = world.find(`coin-${i}`); if (coin === null) continue;
    const p = position(world, coin);
    if (Math.abs(x - p.x) < 0.7 && Math.abs(y - p.y) < 0.9) {
      r.coins++; must(world.despawn(coin)); sound(world); og.assert.reachable("coin collected");
    }
  }
  if (y < -7) r.ended = 2;
  const exit = position(world, world.find("exit")!);
  if (Math.abs(x - exit.x) < 1 && Math.abs(y - exit.y) < 1 && r.coins === 3) { r.ended = 1; og.assert.reachable("platformer cleared"); }
  must(platformerHud(world).set({ coins: r.coins, coinGoal: 3, jumps: r.jumps, ended: r.ended }));
});
export const kit = {
  resources: [Run], systems: [Play],
  start(world: World) {
    setup(world); platformerHud(world);
    rect(world, "pit", 0, -6.5, 22, 0.1, red);
    if (kitForm === "2.5d") {
      // Same checked course and controller on the XY rail, with genuine depth.
      // Geometry dimensions leave Transform.scale (and collider sizes) unchanged.
      for (const name of ["kit-backdrop", "kit-player", "pit", "exit", ...Array.from({ length: 5 }, (_, i) => `ledge-${i}`), ...Array.from({ length: 3 }, (_, i) => `coin-${i}`)]) {
        const entity = world.find(name)!, sprite = must(world.get(entity, og.Sprite));
        const geometry = must(og.render.boxGeometry(world, { width: sprite.width, height: sprite.height, depth: name.startsWith("ledge") ? 1 : 0.4 }));
        const material = must(og.render.standardMaterial(world, { color: sprite.color, roughness: 0.8 }));
        must(world.remove(entity, og.Sprite));
        must(world.insert(entity, og.Mesh, { geometry, material, castShadow: name !== "kit-backdrop", receiveShadow: true }));
      }
      const camera = must(world.resource(og.Camera));
      camera.position = { x: 3, y: 2, z: 22 }; camera.height = 15;
      camera.lookAt({ x: 0, y: -1, z: 0 });
      const light = must(world.spawn({ name: "kit-key-light", quaternion: og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -0.7) }));
      must(world.insert(light, og.DirectionalLight, { color: { r: 0.85, g: 0.92, b: 1 }, intensity: 3 }));
    }
  },
  commands: {},
  facts(world: World) { const r = must(world.resource(Run)); return { coins: r.coins, jumps: r.jumps, ended: r.ended, x: position(world, world.find("kit-player")!).x }; },
};
