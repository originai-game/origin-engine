import { og, type Animation, type Entity, type Vector3, type World } from "@origingame/engine";
import { FOE_TUNING, HERO_TUNING, Hero, LAYER_BODIES, LAYER_RAGDOLLS, LAYER_WORLD, MOVES, Opponent } from "./state.ts";

function jointIndex(anim: Animation, name: string): number {
  const idx = anim.skinJoints[0]?.findIndex((n) => anim.nodes[n] === name) ?? -1;
  if (idx < 0) throw new Error(`Missing skeleton joint: ${name}`);
  return idx;
}

function attachRagdoll(world: World, entity: Entity, anim: Animation): void {
  const names = ["Hips", "Spine01", "Spine", "Head", "LeftArm", "LeftForeArm", "RightArm", "RightForeArm", "LeftUpLeg", "LeftLeg", "RightUpLeg", "RightLeg"];
  const rig = og.physics.ragdollRigFromSkeleton(world, anim.skeleton, names.map((n) => jointIndex(anim, n)));
  if (!rig.ok) throw new Error(rig.reason);
  world.insert(entity, og.Ragdoll, {
    boneMask: names.map((_, i) => i),
    weight: 0,
    blendTime: 0.12,
    mass: 70,
    thickness: 0.3,
    jointLimit: 0.8,
    damping: 1.2,
    layers: 0,
    mask: 0,
  });
  og.physics.setRagdollRig(world, entity, rig.value);
}

function attachRiggedBody(world: World, modelName: string, entityName: string, position: Vector3, facing: number): { entity: Entity; anim: Animation } {
  const animRes = og.load.animation(world, `base/models/${modelName}`);
  const gltfRes = og.load.gltf(world, `base/models/${modelName}`);
  const graphRes = og.load.animgraph(world, `base/anim/${modelName}`);
  if (!animRes.ok) throw new Error(animRes.reason);
  if (!gltfRes.ok) throw new Error(gltfRes.reason);
  if (!graphRes.ok) throw new Error(graphRes.reason);

  const entityRes = world.instantiate(gltfRes.value, { name: entityName, position });
  if (!entityRes.ok) throw new Error(entityRes.reason);
  const entity = entityRes.value;
  world.set(entity, og.Transform, { quaternion: og.transform.fromHeading(facing) });
  world.insert(entity, og.Skeleton, { asset: animRes.value.skeleton, rootMotion: "off" });
  world.insert(entity, og.AnimationGraph, { asset: graphRes.value });
  for (const foot of ["LeftFoot", "RightFoot"]) {
    const f = world.spawn({ name: `${entityName}/${foot}`, parent: entity });
    if (f.ok) {
      world.insert(f.value, og.FootLock, { skeleton: entity, foot: jointIndex(animRes.value, foot), groundReach: 0.35, pelvisDrop: 0.12, release: 0.12, maxDistance: 0.45 });
    }
  }
  attachRagdoll(world, entity, animRes.value);
  return { entity, anim: animRes.value };
}

/** Grounded stone courtyard with flagstone pavement, perimeter walls, columns, and fire braziers. */
export function buildCourtyard(world: World): void {
  const flagDiff = og.load.texture(world, "base/textures/flagstone-diff");
  const flagNor = og.load.texture(world, "base/textures/flagstone-nor");
  const flagArm = og.load.texture(world, "base/textures/flagstone-arm");
  const wallDiff = og.load.texture(world, "base/textures/stone-brick-diff");
  const wallNor = og.load.texture(world, "base/textures/stone-brick-nor");
  const wallArm = og.load.texture(world, "base/textures/stone-brick-arm");

  const floorGeo = og.render.boxGeometry(world, { width: 26, height: 0.5, depth: 26 });
  const floorTile = { x: 9, y: 9 };
  const floorMat = og.render.standardMaterial(world, {
    color: { r: 0.66, g: 0.62, b: 0.58 },
    roughness: 1,
    metalness: 1,
    map: flagDiff.ok ? flagDiff.value : null,
    normalMap: flagNor.ok ? flagNor.value : null,
    roughnessMap: flagArm.ok ? flagArm.value : null,
    aoMap: flagArm.ok ? flagArm.value : null,
    metalnessMap: flagArm.ok ? flagArm.value : null,
    mapRepeat: floorTile,
    normalMapRepeat: floorTile,
    aoMapRepeat: floorTile,
    metalnessMapRepeat: floorTile,
    normalScale: { x: 1.4, y: 1.4 },
    stochastic: 1,
  });
  if (floorGeo.ok && floorMat.ok) {
    const floor = world.spawn({ name: "courtyard-floor", position: { x: 0, y: -0.25, z: 0 } });
    if (floor.ok) {
      world.insert(floor.value, og.Mesh, { geometry: floorGeo.value, material: floorMat.value, receiveShadow: true, castShadow: false });
      world.insert(floor.value, og.Collider, { shape: "box", size: { x: 26, y: 0.5, z: 26 }, layers: LAYER_WORLD });
    }
  }

  const wallTile = { x: 8, y: 2 };
  const wallMat = og.render.standardMaterial(world, {
    color: { r: 0.72, g: 0.68, b: 0.64 },
    roughness: 1,
    metalness: 1,
    map: wallDiff.ok ? wallDiff.value : null,
    normalMap: wallNor.ok ? wallNor.value : null,
    roughnessMap: wallArm.ok ? wallArm.value : null,
    aoMap: wallArm.ok ? wallArm.value : null,
    metalnessMap: wallArm.ok ? wallArm.value : null,
    mapRepeat: wallTile,
    normalMapRepeat: wallTile,
    aoMapRepeat: wallTile,
    metalnessMapRepeat: wallTile,
    grime: 1,
    grimeColor: { r: 0.05, g: 0.045, b: 0.04 },
    grimeHeight: 1.2,
    stains: 0.6,
  });
  const wallNS = og.render.boxGeometry(world, { width: 26, height: 4.5, depth: 1.2 });
  const wallEW = og.render.boxGeometry(world, { width: 1.2, height: 4.5, depth: 26 });
  const wallSpecs: ReadonlyArray<{ name: string; pos: Vector3; size: Vector3; geo: typeof wallNS }> = [
    { name: "wall-north", pos: { x: 0, y: 2.25, z: -12.6 }, size: { x: 26, y: 4.5, z: 1.2 }, geo: wallNS },
    { name: "wall-south", pos: { x: 0, y: 2.25, z: 12.6 }, size: { x: 26, y: 4.5, z: 1.2 }, geo: wallNS },
    { name: "wall-west", pos: { x: -12.6, y: 2.25, z: 0 }, size: { x: 1.2, y: 4.5, z: 26 }, geo: wallEW },
    { name: "wall-east", pos: { x: 12.6, y: 2.25, z: 0 }, size: { x: 1.2, y: 4.5, z: 26 }, geo: wallEW },
  ];
  if (wallMat.ok) {
    for (const w of wallSpecs) {
      if (!w.geo.ok) continue;
      const e = world.spawn({ name: w.name, position: w.pos });
      if (e.ok) {
        world.insert(e.value, og.Mesh, { geometry: w.geo.value, material: wallMat.value, castShadow: true, receiveShadow: true });
        world.insert(e.value, og.Collider, { shape: "box", size: w.size, layers: LAYER_WORLD });
      }
    }
  }

  const colAsset = og.load.gltf(world, "base/models/column");
  const brazierAsset = og.load.gltf(world, "base/models/brazier");
  const fireVfx = og.load.vfx(world, "base/vfx/cinematic-realism/campfire");
  for (const [i, [x, z]] of ([[-8, -8], [8, -8], [-8, 8], [8, 8]] as const).entries()) {
    if (colAsset.ok) {
      const col = world.instantiate(colAsset.value, { name: `column-${i}`, position: { x: x * 1.15, y: 0, z: z * 1.15 } });
      if (col.ok) world.insert(col.value, og.Collider, { shape: "cylinder", radius: 0.65, height: 4.5, offset: { x: 0, y: 2.25, z: 0 }, layers: LAYER_WORLD });
    }
    if (brazierAsset.ok) {
      world.instantiate(brazierAsset.value, { name: `brazier-${i}`, position: { x, y: 0, z } });
    }
    const flame = world.spawn({ name: `brazier-light-${i}`, position: { x, y: 1.45, z } });
    if (flame.ok) {
      world.insert(flame.value, og.PointLight, { color: { r: 1, g: 0.56, b: 0.24 }, intensity: 16, distance: 14, radius: 0.25, castShadow: i < 2 });
      if (fireVfx.ok) world.insert(flame.value, og.Vfx, { asset: fireVfx.value, scale: 0.55, seed: i + 1, startTick: world.tick, despawn: false });
    }
  }

  // Hero architectural focal point: Gothic Ash Gate archway along the north wall (pivot: bottom, height: 5.2m).
  const archAsset = og.load.gltf(world, "base/models/gothic-arch");
  if (archAsset.ok) {
    const arch = world.instantiate(archAsset.value, {
      name: "ash-gate-arch",
      position: { x: 0, y: 0, z: -11.35 },
      scale: { x: 1.15, y: 1.0, z: 1.0 },
    });
    if (arch.ok) {
      const gateGlow = world.spawn({ name: "ash-gate-glow", position: { x: 0, y: 3.1, z: -10.5 } });
      if (gateGlow.ok) {
        world.insert(gateGlow.value, og.PointLight, { color: { r: 1, g: 0.48, b: 0.2 }, intensity: 18, distance: 14, radius: 0.4, castShadow: false });
      }
    }
  }

  // Tattered keep war banners flanking the north gate and side battlements (pivot: bottom, height: 4.1m).
  const bannerAsset = og.load.gltf(world, "base/models/war-banner");
  if (bannerAsset.ok) {
    const bannerPlacements: ReadonlyArray<{ x: number; z: number; yaw: number }> = [
      { x: -5.2, z: -11.45, yaw: 0 },
      { x: 5.2, z: -11.45, yaw: 0 },
      { x: -11.45, z: -3.4, yaw: Math.PI * 0.5 },
      { x: 11.45, z: -3.4, yaw: -Math.PI * 0.5 },
    ];
    for (const [i, b] of bannerPlacements.entries()) {
      world.instantiate(bannerAsset.value, {
        name: `war-banner-${i}`,
        position: { x: b.x, y: 0, z: b.z },
        quaternion: og.transform.fromHeading(b.yaw),
      });
    }
  }

  // Perimeter courtyard dressing kept strictly outside the central [-6.5..6.5] combat lane.
  const barrelAsset = og.load.gltf(world, "base/models/barrel");
  const crateAsset = og.load.gltf(world, "base/models/crate");
  const lanternAsset = og.load.gltf(world, "base/models/lantern");
  for (const [i, [x, z, yaw]] of ([[-10.4, -9.8, 0.4], [10.4, -9.8, -0.5], [-10.5, 9.6, 1.1], [10.5, 9.6, -1.2]] as const).entries()) {
    if (barrelAsset.ok) {
      world.instantiate(barrelAsset.value, { name: `barrel-${i}`, position: { x, y: 0, z }, quaternion: og.transform.fromHeading(yaw) });
    }
    if (crateAsset.ok) {
      world.instantiate(crateAsset.value, { name: `crate-${i}`, position: { x: x + (x < 0 ? 1.1 : -1.1), y: 0, z: z + (z < 0 ? -0.4 : 0.4) }, quaternion: og.transform.fromHeading(yaw * 0.7) });
    }
    if (lanternAsset.ok) {
      world.instantiate(lanternAsset.value, { name: `lantern-${i}`, position: { x: x + (x < 0 ? 1.1 : -1.1), y: 0.92, z: z + (z < 0 ? -0.4 : 0.4) } });
    }
  }

  const sun = world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.45, y: -0.6, z: 0.65 }) });
  if (sun.ok) world.insert(sun.value, og.DirectionalLight, { color: { r: 0.95, g: 0.84, b: 0.72 }, intensity: 1.6, castShadow: true, shadowDistance: 36 });
  const dayNight = world.resource(og.DayNight);
  if (dayNight.ok) {
    dayNight.value.enabled = true;
    dayNight.value.start = 17.6;
    dayNight.value.speed = 0;
  }
}

export function defineCombatInputs(world: World): void {
  og.input.defineAction(world, { name: "move", label: "Move", kind: "axis2", actionMap: "gameplay", bindings: [{ up: "KeyW", down: "KeyS", left: "KeyA", right: "KeyD" }, { control: "pad.leftXY" }] });
  og.input.defineAction(world, { name: "look", label: "Camera", kind: "axis2", actionMap: "gameplay", bindings: [{ control: "mouse.xy" }, { control: "pad.rightXY", scale: 12 }] });
  og.input.defineAction(world, { name: "attack", label: "Attack", actionMap: "gameplay", bufferTicks: 10, bindings: [{ control: "mouse.left" }, { control: "KeyJ" }, { control: "pad.x" }] });
  og.input.defineAction(world, { name: "heavy", label: "Heavy", actionMap: "gameplay", bufferTicks: 10, bindings: [{ control: "mouse.right" }, { control: "KeyK" }, { control: "pad.y" }] });
  og.input.defineAction(world, { name: "dodge", label: "Dodge", actionMap: "gameplay", bufferTicks: 8, bindings: [{ control: "Space" }, { control: "KeyL" }, { control: "pad.a" }] });
  og.input.defineAction(world, { name: "parry", label: "Parry", actionMap: "gameplay", bufferTicks: 6, bindings: [{ control: "KeyF" }, { control: "KeyQ" }, { control: "pad.rightBumper" }] });
}

export function buildFighters(world: World): void {
  const heroBody = attachRiggedBody(world, "knight", "knight", { x: 0, y: 0, z: 3.2 }, Math.PI);
  const k = heroBody.entity;
  world.insert(k, Hero, {});
  world.insert(k, og.Collider, { shape: "capsule", radius: 0.34, height: 1.1, offset: { x: 0, y: 0.89, z: 0 }, layers: LAYER_BODIES });
  world.insert(k, og.CharacterController, { mass: 85, pushStrength: 600, stepHeight: 0.25, snapDistance: 0.3 });
  world.insert(k, og.HurtVolume, { shape: "capsule", radius: 0.4, height: 1.1, offset: { x: 0, y: 0.9, z: 0 }, team: 1 });
  world.insert(k, og.Health, { value: HERO_TUNING.health, max: HERO_TUNING.health });
  world.insert(k, og.Hurt, { invulnerableTicks: 16, staggerTicks: 16, knockback: 3.0 });

  // Unified BoneAttachment by bone name (inheritScale: false strips FBX cm scale cleanly).
  const swordGltf = og.load.gltf(world, "base/models/sword");
  if (!swordGltf.ok) throw new Error(swordGltf.reason);
  const swordRes = world.instantiate(swordGltf.value, { name: "knight/sword", parent: k });
  if (!swordRes.ok) throw new Error(swordRes.reason);
  const sword = swordRes.value;
  world.insert(sword, og.BoneAttachment, { bone: "RightHand", inheritScale: false });
  world.set(sword, og.Transform, {
    position: { x: -0.02, y: 0.08, z: 0.42 },
    quaternion: { x: -0.5, y: -0.5, z: 0.5, w: 0.5 },
    scale: { x: 0.56, y: 0.56, z: 0.56 },
  });
  world.insert(sword, og.HitVolume, { shape: "capsule", radius: 0.3, height: 1.4, offset: { x: 0, y: -0.25, z: 0 }, team: 1, owner: k });

  const makeMove = (name: string, data: (typeof MOVES)[keyof typeof MOVES], links: Entity[] = []): Entity => {
    const m = world.spawn({ name });
    if (!m.ok) throw new Error(m.reason);
    world.insert(m.value, og.AttackMove, { ...data, links });
    return m.value;
  };
  const makeLink = (name: string, action: string, to: Entity, open: number, close: number): Entity => {
    const l = world.spawn({ name });
    if (!l.ok) throw new Error(l.reason);
    world.insert(l.value, og.AttackLink, { action, to, open, close });
    return l.value;
  };
  const heavy = makeMove("move/heavy", MOVES.heavy);
  const backslash = makeMove("move/backslash", MOVES.backslash, [
    makeLink("link/back-heavy", "attack", heavy, 12, 42),
    makeLink("link/back-heavy2", "heavy", heavy, 12, 42),
  ]);
  const slash = makeMove("move/slash", MOVES.slash, [
    makeLink("link/slash-back", "attack", backslash, 10, 36),
    makeLink("link/slash-heavy", "heavy", heavy, 10, 36),
  ]);
  world.insert(k, og.Attack, {
    starters: [
      makeLink("link/start-slash", "attack", slash, 0, 0),
      makeLink("link/start-heavy", "heavy", heavy, 0, 0),
    ],
    volumes: [sword],
  });

  world.insert(k, og.OrbitCamera, {
    target: { x: 0, y: 1.45, z: 0 },
    shoulderOffset: { x: 0.55, y: 0.1 },
    distance: 4.5,
    minDistance: 2.4,
    maxDistance: 7.0,
    azimuth: 0.18,
    polar: 1.36,
    minPolarAngle: 0.7,
    maxPolarAngle: 1.75,
    lookAction: "look",
    rotateSpeed: 1,
    smoothTime: 0.08,
    collide: true,
    radius: 0.25,
    recoverTime: 0.25,
    collisionMask: LAYER_WORLD,
  });
  const cam = world.resource(og.Camera);
  if (cam.ok) {
    cam.value.fov = 55;
    cam.value.near = 0.05;
  }

  // Opponent revenant standing across the courtyard.
  const foeBody = attachRiggedBody(world, "revenant", "revenant-0", { x: 0, y: 0, z: -2.0 }, 0);
  const f = foeBody.entity;
  const glow = world.spawn({ name: "revenant-0/telegraph", parent: f, position: { x: 0, y: 1.65, z: 0.35 } });
  const telegraphLight = glow.ok ? glow.value : (0 as Entity);
  if (glow.ok) world.insert(glow.value, og.PointLight, { color: { r: 1, g: 0.25, b: 0.12 }, intensity: 0, distance: 5 });

  world.insert(f, Opponent, { telegraphLight });
  world.insert(f, og.Collider, { shape: "capsule", radius: 0.38, height: 1.15, offset: { x: 0, y: 0.92, z: 0 }, layers: LAYER_BODIES });
  world.insert(f, og.CharacterController, { mass: 110, pushStrength: 500, stepHeight: 0.25, snapDistance: 0.3 });
  world.insert(f, og.HurtVolume, { shape: "capsule", radius: 0.55, height: 1.25, offset: { x: 0, y: 0.95, z: 0 }, team: 2 });
  world.insert(f, og.Health, { value: FOE_TUNING.health, max: FOE_TUNING.health });
  world.insert(f, og.Hurt, { invulnerableTicks: 6, staggerTicks: 14, knockback: 2.2 });

  const axeGltf = og.load.gltf(world, "base/models/axe");
  if (axeGltf.ok) {
    const axeRes = world.instantiate(axeGltf.value, { name: "revenant-0/axe", parent: f });
    if (axeRes.ok) {
      world.insert(axeRes.value, og.BoneAttachment, { bone: "RightHand", inheritScale: false });
      world.set(axeRes.value, og.Transform, {
        position: { x: 0.02, y: 0.06, z: 0.38 },
        quaternion: { x: -0.5, y: -0.5, z: 0.5, w: 0.5 },
        scale: { x: 0.62, y: 0.62, z: 0.62 },
      });
      world.insert(axeRes.value, og.HitVolume, { shape: "capsule", radius: 0.32, height: 1.25, offset: { x: 0, y: -0.2, z: 0 }, team: 2, owner: f, active: false });
    }
  }
}

export function triggerRagdoll(world: World, entity: Entity, impulse: Vector3): void {
  world.set(entity, og.Ragdoll, { weight: 1, layers: LAYER_RAGDOLLS, mask: LAYER_WORLD | LAYER_RAGDOLLS, impulse });
}
