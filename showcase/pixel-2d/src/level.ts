import { og, type FlipbookInfo, type World } from "@origingame/engine";
import { BreakCrate, CavernRun, HERO_TUNING, LAYER, LEVEL_TOP, PatrolSlime, Runner, Shard, TEXELS, VIEW_HEIGHT, VIEW_WIDTH } from "./state.ts";

export const HERO_SPRITE_GRAPH = {
  params: ["speed", "grounded", "vy", "attack", "land"],
  motions: {
    idle: { kind: "clip", clip: "idle" },
    run: { kind: "clip", clip: "run" },
    rise: { kind: "clip", clip: "rise" },
    fall: { kind: "clip", clip: "fall" },
    land: { kind: "clip", clip: "land", looping: false },
    attack: { kind: "clip", clip: "attack", looping: false },
  },
  layers: [
    {
      name: "base",
      entry: "idle",
      states: (["idle", "run", "rise", "fall", "land", "attack"] as const).map((s) => ({ name: s, motion: s })),
      transitions: [
        { to: "attack", conditions: [{ param: "attack", op: "gt", value: 0.5 }] },
        { from: "attack", to: "fall", exit: 1, conditions: [{ param: "grounded", op: "lt", value: 0.5 }] },
        { from: "attack", to: "run", exit: 1, conditions: [{ param: "speed", op: "gt", value: 0.6 }] },
        { from: "attack", to: "idle", exit: 1, conditions: [{ param: "speed", op: "le", value: 0.6 }] },
        { from: "idle", to: "rise", conditions: [{ param: "grounded", op: "lt", value: 0.5 }, { param: "vy", op: "gt", value: 0.5 }] },
        { from: "run", to: "rise", conditions: [{ param: "grounded", op: "lt", value: 0.5 }, { param: "vy", op: "gt", value: 0.5 }] },
        { from: "idle", to: "fall", conditions: [{ param: "grounded", op: "lt", value: 0.5 }] },
        { from: "run", to: "fall", conditions: [{ param: "grounded", op: "lt", value: 0.5 }] },
        { from: "rise", to: "fall", conditions: [{ param: "vy", op: "le", value: 0.5 }] },
        { from: "rise", to: "idle", conditions: [{ param: "grounded", op: "gt", value: 0.5 }] },
        { from: "fall", to: "land", conditions: [{ param: "grounded", op: "gt", value: 0.5 }, { param: "land", op: "gt", value: 0.5 }] },
        { from: "fall", to: "run", conditions: [{ param: "grounded", op: "gt", value: 0.5 }, { param: "speed", op: "gt", value: 0.6 }] },
        { from: "fall", to: "idle", conditions: [{ param: "grounded", op: "gt", value: 0.5 }] },
        { from: "land", to: "run", conditions: [{ param: "speed", op: "gt", value: 0.6 }] },
        { from: "land", to: "idle", exit: 1, conditions: [{ param: "speed", op: "le", value: 0.6 }] },
        { from: "idle", to: "run", conditions: [{ param: "speed", op: "gt", value: 0.6 }] },
        { from: "run", to: "idle", conditions: [{ param: "speed", op: "le", value: 0.6 }] },
      ],
    },
  ],
  sprite: true,
} as const;

const CAMERA_LOW = VIEW_HEIGHT / 2;
const TORCH_COLOR = { r: 1, g: 0.64, b: 0.28 };

function clipIndex(info: FlipbookInfo, name: string): number {
  const idx = og.anim.clip(info, name);
  return idx >= 0 ? idx : 0;
}

export function definePlatformerInputs(world: World): void {
  og.input.defineAction(world, {
    name: "move",
    label: "Run",
    kind: "axis",
    actionMap: "gameplay",
    bindings: [{ negative: "KeyA", positive: "KeyD" }, { negative: "ArrowLeft", positive: "ArrowRight" }, { control: "pad.leftX" }],
    deadzone: 0.2,
  });
  og.input.defineAction(world, {
    name: "jump",
    label: "Jump",
    actionMap: "gameplay",
    bufferTicks: 8,
    bindings: [{ control: "Space" }, { control: "KeyW" }, { control: "ArrowUp" }, { control: "pad.a" }],
  });
  og.input.defineAction(world, {
    name: "dash",
    label: "Dash",
    actionMap: "gameplay",
    bufferTicks: 6,
    bindings: [{ control: "ShiftLeft" }, { control: "KeyK" }, { control: "pad.b" }],
  });
  og.input.defineAction(world, {
    name: "attack",
    label: "Slash",
    actionMap: "gameplay",
    bufferTicks: 8,
    bindings: [{ control: "KeyJ" }, { control: "KeyX" }, { control: "pad.x" }],
  });
  og.input.defineAction(world, {
    name: "down",
    label: "Drop",
    actionMap: "gameplay",
    bindings: [{ control: "KeyS" }, { control: "ArrowDown" }, { control: "pad.down" }],
  });
}

export function buildCavernLevel(world: World): void {
  const heroSheet = og.load.flipbook(world, "base/sprites/hero");
  const slimeSheet = og.load.flipbook(world, "base/sprites/slime");
  const emberSheet = og.load.flipbook(world, "base/sprites/ember");
  const propsSheet = og.load.flipbook(world, "base/sprites/props");
  const levelMap = og.load.tilemap(world, "base/tiles/level");
  const heroGraph = og.anim.graph(world, HERO_SPRITE_GRAPH);
  if (!heroSheet.ok || !slimeSheet.ok || !emberSheet.ok || !propsSheet.ok || !levelMap.ok || !heroGraph.ok) {
    throw new Error("Failed to load required pixel-2d assets");
  }

  // Parallax dusk forest backdrops: the engine scrolls each by its map
  // layer's own parallax (content/backdrop); `top` is where its top edge
  // stands with the camera at its lowest.
  const bands: ReadonlyArray<[string, number, number]> = [
    ["sky", LAYER.sky, CAMERA_LOW + 10.5],
    ["mountains", LAYER.mountains, 19],
    ["ruins", LAYER.ruins, 17],
    ["forest", LAYER.forest, 21],
  ];
  for (const [id, layer, top] of bands) {
    const map = og.load.tilemap(world, `base/backdrop/${id}`);
    if (!map.ok) continue;
    const py = map.value.layers[0]?.parallax.y ?? 1;
    const e = world.spawn({ name: `backdrop-${id}`, position: { x: 0, y: top - (1 - py) * CAMERA_LOW, z: 0 } });
    if (e.ok) world.insert(e.value, og.Tilemap, { map: map.value.map, layer, collision: false });
  }

  // Tilemap terrain with solid collision + one-way plank bridge.
  const levelEnt = world.spawn({ name: "level", position: { x: 0, y: LEVEL_TOP, z: 0 } });
  if (levelEnt.ok) {
    world.insert(levelEnt.value, og.Tilemap, { map: levelMap.value.map, layer: LAYER.level, collision: true });
  }

  // 2D atmospheric lighting with soft-shadow point lights.
  const lighting = world.resource(og.Lighting2D);
  if (lighting.ok) {
    Object.assign(lighting.value, { enabled: true, ambient: { r: 0.34, g: 0.33, b: 0.46 }, minLayer: LAYER.lit, maxLayer: 40 });
  }

  const run = world.resource(CavernRun);
  let shardCount = 0;
  let slimeCount = 0;

  const spawnSlime = (x: number, y: number, range: number) => {
    const e = world.spawn({ name: `slime-${slimeCount++}`, position: { x, y, z: 0 } });
    if (!e.ok) return;
    world.insert(e.value, og.Sprite, {
      width: slimeSheet.value.frameWidth / TEXELS,
      height: slimeSheet.value.frameHeight / TEXELS,
      layer: LAYER.creatures,
    });
    world.insert(e.value, og.Flipbook, { sheet: slimeSheet.value.sheet, clip: clipIndex(slimeSheet.value, "hop") });
    world.insert(e.value, PatrolSlime, { homeX: x, range, dir: slimeCount % 2 === 0 ? 1 : -1 });
  };

  for (const o of levelMap.value.objects) {
    const x = o.position.x;
    const y = LEVEL_TOP + o.position.y;
    if (o.kind === "spawn") {
      const hero = world.spawn({ name: "hero", position: { x, y, z: 0 } });
      if (!hero.ok) continue;
      world.insert(hero.value, Runner, {});
      world.insert(hero.value, og.Sprite, {
        width: heroSheet.value.frameWidth / TEXELS,
        height: heroSheet.value.frameHeight / TEXELS,
        layer: LAYER.hero,
      });
      world.insert(hero.value, og.Flipbook, { sheet: heroSheet.value.sheet, clip: clipIndex(heroSheet.value, "idle") });
      world.insert(hero.value, og.AnimationGraph, { asset: heroGraph.value });
      world.insert(hero.value, og.Collider, { shape: "box", size: { x: 0.9, y: 2.0, z: 1 }, offset: { x: 0, y: 1.0, z: 0 }, layers: 4, mask: 1 | 2 });
      world.insert(hero.value, og.PlatformerController, {
        maxSpeed: HERO_TUNING.maxSpeed,
        jumpHeight: HERO_TUNING.jumpHeight,
        timeToApex: HERO_TUNING.timeToApex,
        coyoteTime: 0.14,
        jumpBuffer: 0.12,
        airJumps: 1,
        oneWayMask: 2,
      });
      world.insert(hero.value, og.Follow2D, {
        offset: { x: 0, y: 2.8 },
        deadZone: { x: 0.5, y: 1.4 },
        smoothTime: 0.2,
        smoothTimeY: 0.4,
        lookAhead: 0.3,
        lookAheadMax: { x: 3.5, y: 0 },
        clamp: true,
        boundsMin: { x: VIEW_WIDTH / 2, y: CAMERA_LOW },
        boundsMax: { x: 141 - VIEW_WIDTH / 2 + 2, y: CAMERA_LOW + 1.5 },
      });
      // Soft-shadow lantern carried by the hero.
      const lantern = world.spawn({ name: "hero/lantern", parent: hero.value, position: { x: 0.55, y: 1.3, z: 0 } });
      if (lantern.ok) {
        world.insert(lantern.value, og.Light2D, { color: TORCH_COLOR, intensity: 1.7, distance: 7.5, falloff: 1.5, castShadows: true });
      }
      if (run.ok) run.value.checkpointX = x;
    } else if (o.kind === "ember") {
      const e = world.spawn({ name: `shard-${shardCount++}`, position: { x, y: y + 0.5, z: 0 } });
      if (!e.ok) continue;
      world.insert(e.value, Shard, { homeY: y + 0.5, phase: x * 0.25 });
      world.insert(e.value, og.Sprite, {
        width: emberSheet.value.frameWidth / TEXELS,
        height: emberSheet.value.frameHeight / TEXELS,
        layer: LAYER.creatures,
        glow: 0.7,
      });
      world.insert(e.value, og.Flipbook, { sheet: emberSheet.value.sheet, clip: 0, time: (x * 0.13) % 0.6 });
      world.insert(e.value, og.Light2D, { color: { r: 1, g: 0.58, b: 0.22 }, intensity: 1.0, distance: 3.2, falloff: 1.6, castShadows: false });
    } else if (o.kind === "slime") {
      spawnSlime(x, y, Number(o.properties["range"] ?? 3));
    } else if (o.kind === "lamp") {
      const e = world.spawn({ name: o.name, position: { x, y, z: 0 } });
      if (!e.ok) continue;
      world.insert(e.value, og.Sprite, {
        width: propsSheet.value.frameWidth / TEXELS,
        height: propsSheet.value.frameHeight / TEXELS,
        layer: LAYER.props,
      });
      world.insert(e.value, og.Flipbook, { sheet: propsSheet.value.sheet, clip: clipIndex(propsSheet.value, "lamp-post"), playing: false });
      const torch = world.spawn({ name: `${o.name}/torch`, parent: e.value, position: { x: 0.2, y: 2.35, z: 0 } });
      if (torch.ok) {
        world.insert(torch.value, og.Light2D, { color: TORCH_COLOR, intensity: 1.85, distance: 8.5, falloff: 1.5, castShadows: true });
      }
    }
  }

  // Place a patrolling cavern slime and destructible crates along the opening meadow so gameplay engages immediately.
  spawnSlime(16.5, 5, 2.2);
  for (const [i, cx] of ([12.5, 21.5] as const).entries()) {
    const crate = world.spawn({ name: `crate-${i}`, position: { x: cx, y: 5, z: 0 } });
    if (!crate.ok) continue;
    world.insert(crate.value, BreakCrate, { hp: 1, broken: false });
    world.insert(crate.value, og.Sprite, {
      width: propsSheet.value.frameWidth / TEXELS,
      height: propsSheet.value.frameHeight / TEXELS,
      layer: LAYER.props,
    });
    world.insert(crate.value, og.Flipbook, { sheet: propsSheet.value.sheet, clip: clipIndex(propsSheet.value, "crate"), playing: false });
    world.insert(crate.value, og.Collider, { shape: "box", size: { x: 1.1, y: 1.1, z: 1 }, offset: { x: 0, y: 0.55, z: 0 }, layers: 1 });
  }

  if (run.ok) run.value.totalShards = shardCount;

  const fireflies = og.load.vfx(world, "base/fx/fireflies");
  if (fireflies.ok) {
    const amb = world.spawn({ name: "ambient-fireflies", position: { x: 16, y: 7.5, z: 0 } });
    if (amb.ok) world.insert(amb.value, og.Vfx, { asset: fireflies.value, startTick: world.tick, layered: true, layer: LAYER.vfx });
  }

  const cam = world.resource(og.Camera);
  if (cam.ok) {
    cam.value.orthographic = true;
    cam.value.height = VIEW_HEIGHT;
    cam.value.position = { x: VIEW_WIDTH / 2, y: CAMERA_LOW + 1, z: 50 };
    cam.value.background = { r: 0.1, g: 0.08, b: 0.18 };
  }
}
