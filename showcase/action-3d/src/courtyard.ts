// The keep's inner courtyard: flagstones strewn with rubble and old stains, curtain walls with a barred gate, a
// colonnade, burning braziers, crates and barrels the fight knocks about,
// the dusk sun and the air. Everything that stands still is a static
// collider on the WORLD layer; crates and barrels are dynamic bodies on PROPS.
import { og, type Decal, type Entity, type Material, type Quaternion, type Sound, type Vector3, type World } from "@origingame/engine";
import { must, yaw } from "./util.ts";

/** Collision layers, as bits. */
export const WORLD = 1;
export const BODIES = 2;
export const PROPS = 4;
export const RAGDOLLS = 8;

/** The courtyard's inner half-width: the walls' faces stand at ±HALF. */
export const HALF = 11;
const WALL_HEIGHT = 5.5;
const WALL_THICK = 1.2;

export const COLUMNS: readonly [number, number][] = [[-6.5, -6], [-6.5, 0], [-6.5, 6], [6.5, -6], [6.5, 0], [6.5, 6]];
export const BRAZIERS: readonly [number, number][] = [[-3.2, -7.8], [3.2, -7.8], [-9, 8.6], [9, 8.6]];

interface Surfaces {
  flags: Material;
  wall: (u: number, v: number) => Material;
  iron: Material;
}

function surfaces(world: World): Surfaces {
  const tex = (id: string) => must(og.load.texture(world, `base/textures/${id}`));
  const flag = { d: tex("flagstone-diff"), a: tex("flagstone-arm"), n: tex("flagstone-nor") };
  const brick = { d: tex("stone-brick-diff"), a: tex("stone-brick-arm"), n: tex("stone-brick-nor") };
  // The floor repeats a 2.4 m tile of flagstones; random tiling hides the repeat.
  const tile = { x: 2 * HALF / 2.4, y: 2 * HALF / 2.4 };
  const flags = must(og.render.standardMaterial(world, {
    map: flag.d, normalMap: flag.n, aoMap: flag.a, roughnessMap: flag.a, metalnessMap: flag.a,
    mapRepeat: tile, normalMapRepeat: tile, aoMapRepeat: tile, metalnessMapRepeat: tile,
    color: { r: 0.66, g: 0.62, b: 0.58 }, roughness: 1, metalness: 1, normalScale: { x: 1.4, y: 1.4 }, stochastic: 1,
  }));
  const walls = new Map<string, Material>();
  const wall = (u: number, v: number) => {
    const key = `${u}x${v}`;
    const old = walls.get(key);
    if (old) return old;
    const repeat = { x: u / 2.5, y: v / 2.5 };
    const m = must(og.render.standardMaterial(world, {
      map: brick.d, normalMap: brick.n, aoMap: brick.a, roughnessMap: brick.a, metalnessMap: brick.a,
      mapRepeat: repeat, normalMapRepeat: repeat, aoMapRepeat: repeat, metalnessMapRepeat: repeat,
      color: { r: 0.72, g: 0.68, b: 0.64 }, roughness: 1, metalness: 1,
      grime: 1, grimeColor: { r: 0.05, g: 0.045, b: 0.04 }, grimeHeight: 1.2, stains: 0.6,
    }));
    walls.set(key, m);
    return m;
  };
  const iron = must(og.render.standardMaterial(world, { color: { r: 0.05, g: 0.045, b: 0.04 }, roughness: 0.55, metalness: 0.9 }));
  return { flags, wall, iron };
}

/** A box of stone (drawn and solid), its texture tiled by the face it shows the courtyard. */
function block(world: World, s: Surfaces, name: string, at: Vector3, size: Vector3, face: [number, number]): Entity {
  const e = must(world.spawn({ name, position: at }));
  const geometry = must(og.render.boxGeometry(world, { width: size.x, height: size.y, depth: size.z }));
  must(world.insert(e, og.Mesh, { geometry, material: s.wall(face[0], face[1]), castShadow: true, receiveShadow: true }));
  must(world.insert(e, og.Collider, { shape: "box", size, layers: WORLD }));
  return e;
}

function walls(world: World, s: Surfaces): void {
  const h = WALL_HEIGHT;
  const t = WALL_THICK;
  const span = 2 * HALF + 2 * t;
  const off = HALF + t / 2;
  block(world, s, "wall-south", { x: 0, y: h / 2, z: off }, { x: span, y: h, z: t }, [span, h]);
  block(world, s, "wall-west", { x: -off, y: h / 2, z: 0 }, { x: t, y: h, z: 2 * HALF }, [2 * HALF, h]);
  block(world, s, "wall-east", { x: off, y: h / 2, z: 0 }, { x: t, y: h, z: 2 * HALF }, [2 * HALF, h]);
  // The north wall: a gate 4 m wide and 3.6 m high, barred by a portcullis.
  const gate = 4;
  const side = (span - gate) / 2;
  block(world, s, "wall-north-w", { x: -(gate + side) / 2, y: h / 2, z: -off }, { x: side, y: h, z: t }, [side, h]);
  block(world, s, "wall-north-e", { x: (gate + side) / 2, y: h / 2, z: -off }, { x: side, y: h, z: t }, [side, h]);
  block(world, s, "gate-lintel", { x: 0, y: (h + 3.6) / 2, z: -off }, { x: gate, y: h - 3.6, z: t }, [gate, h - 3.6]);
  // Merlons along every wall top, and the gate towers' taller ones.
  let k = 0;
  for (let x = -HALF; x <= HALF; x += 2) {
    block(world, s, `merlon-${k++}`, { x, y: h + 0.45, z: off + 0.25 }, { x: 1, y: 0.9, z: 0.7 }, [1, 0.9]);
    block(world, s, `merlon-${k++}`, { x, y: h + 0.45, z: -off - 0.25 }, { x: 1, y: 0.9, z: 0.7 }, [1, 0.9]);
    block(world, s, `merlon-${k++}`, { x: -off - 0.25, y: h + 0.45, z: x }, { x: 0.7, y: 0.9, z: 1 }, [1, 0.9]);
    block(world, s, `merlon-${k++}`, { x: off + 0.25, y: h + 0.45, z: x }, { x: 0.7, y: 0.9, z: 1 }, [1, 0.9]);
  }
  for (const x of [-3.4, 3.4]) block(world, s, `gate-tower-${x}`, { x, y: (h + 2.4) / 2, z: -off + 0.1 }, { x: 2.2, y: h + 2.4, z: t + 1 }, [2.2, h + 2.4]);
  // The portcullis: iron bars across the gate, and the dark passage beyond.
  const bar = must(og.render.boxGeometry(world, { width: 0.07, height: 3.6, depth: 0.07 }));
  const rail = must(og.render.boxGeometry(world, { width: gate, height: 0.08, depth: 0.08 }));
  for (let i = 0; i < 9; i++) {
    const e = must(world.spawn({ name: `portcullis-bar-${i}`, position: { x: -gate / 2 + 0.25 + i * 0.44, y: 1.8, z: -off + 0.2 } }));
    must(world.insert(e, og.Mesh, { geometry: bar, material: s.iron, castShadow: true, receiveShadow: true }));
  }
  for (const y of [0.9, 1.9, 2.9]) {
    const e = must(world.spawn({ name: `portcullis-rail-${y}`, position: { x: 0, y, z: -off + 0.2 } }));
    must(world.insert(e, og.Mesh, { geometry: rail, material: s.iron, castShadow: true, receiveShadow: true }));
  }
  const gateCollider = must(world.spawn({ name: "portcullis", position: { x: 0, y: 1.8, z: -off + 0.2 } }));
  must(world.insert(gateCollider, og.Collider, { shape: "box", size: { x: gate, y: 3.6, z: 0.2 }, layers: WORLD }));
  block(world, s, "gate-passage", { x: 0, y: 1.8, z: -off - 2.2 }, { x: gate, y: 3.6, z: 0.5 }, [gate, 3.6]);
}

function floor(world: World, s: Surfaces): void {
  const plane = must(og.render.planeGeometry(world, { width: 2 * HALF, height: 2 * HALF }));
  const flat: Quaternion = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2);
  const e = must(world.spawn({ name: "flagstones", quaternion: flat }));
  must(world.insert(e, og.Mesh, { geometry: plane, material: s.flags, receiveShadow: true }));
  const slab = must(world.spawn({ name: "ground", position: { x: 0, y: -0.5, z: 0 } }));
  must(world.insert(slab, og.Collider, { shape: "box", size: { x: 2 * HALF + 6, y: 1, z: 2 * HALF + 6 }, layers: WORLD, friction: 0.9 }));
}

/** Fallen masonry along the walls and at the broken columns' feet: stones of the walls' own brick, lying still. */
function rubble(world: World, s: Surfaces): void {
  // A coarse sphere reads as a hewn stone (and needs no engine module beyond the core).
  const stone = must(og.render.sphereGeometry(world, { radius: 0.5, widthSegments: 6, heightSegments: 4 }));
  const material = s.wall(1, 1);
  // [x, z, size, turn]: heaps by the walls and the broken columns, a few strays in the yard.
  const stones: [number, number, number, number][] = [
    [-6.1, 0.6, 0.34, 0.4], [-5.8, -0.4, 0.22, 1.9], [-7.1, 0.9, 0.18, 2.6], [-6.9, -0.7, 0.26, 0.8], [-5.6, 1.3, 0.12, 1.2],
    [6.0, 6.5, 0.3, 2.2], [7.0, 5.6, 0.2, 0.3], [6.2, 5.4, 0.14, 1.4], [7.2, 6.9, 0.24, 3.0],
    [-10.3, -8.6, 0.42, 0.5], [-9.7, -9.8, 0.3, 1.7], [-10.2, -7.4, 0.2, 2.9], [-8.9, -10.1, 0.18, 0.9],
    [10.2, -9.4, 0.36, 2.4], [9.4, -10.2, 0.24, 0.2], [10.3, -8.2, 0.16, 1.5],
    [-10.3, 2.4, 0.22, 1.1], [10.2, -2.6, 0.26, 2.7], [-4.4, 10.3, 0.3, 0.6], [4.8, 10.2, 0.22, 1.8],
    [-2.6, 3.4, 0.09, 0.3], [1.9, -3.8, 0.11, 2.2], [3.6, 2.2, 0.08, 1.0], [-3.9, -4.6, 0.1, 2.8], [0.8, 5.1, 0.07, 0.5],
  ];
  stones.forEach(([x, z, size, turn], i) => {
    const flat = 0.45 + 0.2 * ((i * 7) % 3);
    const e = must(world.spawn({ name: `rubble-${i}`, position: { x, y: size * flat * 0.35, z }, quaternion: yaw(turn) }));
    must(world.set(e, og.Transform, { scale: { x: size * 2, y: size * 2 * flat, z: size * 1.7 } }));
    must(world.insert(e, og.Mesh, { geometry: stone, material, castShadow: true, receiveShadow: true }));
  });
}

/** Old stains on the flags: soot under the fires, dried blood where earlier fights ended, damp by the walls. */
function stains(world: World): void {
  const down: Quaternion = og.transform.fromAxisAngle({ x: 1, y: 0, z: 0 }, -Math.PI / 2);
  const mark = (name: string, x: number, z: number, w: number, d: number, decal: Partial<Decal>) => {
    const e = must(world.spawn({ name, position: { x, y: 0, z }, quaternion: down }));
    // Shallow: it stains the flags, never the boots standing on them or a body lying there.
    must(world.set(e, og.Transform, { scale: { x: w, y: d, z: 0.05 } }));
    must(world.insert(e, og.Decal, decal));
  };
  BRAZIERS.forEach(([x, z], i) => mark(`soot-${i}`, x, z, 3.4, 3.4, { color: { r: 0.03, g: 0.025, b: 0.02 }, opacity: 0.8, roughness: 1 }));
  const blood: [number, number, number, number][] = [[4.6, 3.2, 1.2, 0.9], [-4.4, -3.3, 0.9, 1.3], [2.2, -5.2, 0.8, 0.7], [-3.6, 4.6, 0.7, 1.0]];
  blood.forEach(([x, z, w, d], i) => mark(`blood-${i}`, x, z, w, d, { color: { r: 0.06, g: 0.012, b: 0.008 }, opacity: 0.65, roughness: 0.4 }));
  const damp: [number, number, number, number][] = [[-9.8, 0, 2.2, 7], [9.8, 0, 2.2, 7], [0, 9.9, 9, 1.8], [-5, -9.9, 5, 1.6], [5, -9.9, 5, 1.6]];
  damp.forEach(([x, z, w, d], i) => mark(`damp-${i}`, x, z, w, d, { color: { r: 0.45, g: 0.42, b: 0.4 }, opacity: 0.6, wet: true, roughness: 0.25 }));
}

function model(world: World, id: string, name: string, at: Vector3, scale: number, turn = 0): Entity {
  const e = must(world.instantiate(must(og.load.gltf(world, `base/models/${id}`)), { name, position: at }));
  must(world.set(e, og.Transform, { scale: { x: scale, y: scale, z: scale }, quaternion: yaw(turn) }));
  return e;
}

function colonnade(world: World): void {
  // Meshy props stand 1.9 m tall about their centre.
  COLUMNS.forEach(([x, z], i) => {
    // Two of the six are broken stumps.
    const broken = i === 1 || i === 5;
    const s = broken ? 1.25 : 2.3;
    const e = model(world, "column", `column-${i}`, { x, y: 0.95 * s, z }, s, i * 1.3);
    if (broken) must(world.set(e, og.Transform, { scale: { x: 2.3, y: s, z: 2.3 } }));
    must(world.insert(e, og.Collider, { shape: "cylinder", radius: 0.31, height: 1.9, layers: WORLD }));
  });
}

/** The braziers: each a fire (the vfx pack's campfire), its warm light and its crackle. */
function braziers(world: World, sounds: { fire: Sound }): void {
  const fire = must(og.load.vfx(world, "base/vfx/cinematic-realism/campfire"));
  const embers = must(og.load.vfx(world, "base/vfx/cinematic-realism/embers"));
  BRAZIERS.forEach(([x, z], i) => {
    const e = model(world, "brazier", `brazier-${i}`, { x, y: 0.55, z }, 0.58, i);
    must(world.insert(e, og.Collider, { shape: "cylinder", radius: 0.75, height: 1.9, layers: WORLD }));
    must(og.vfx.spawn(world, { asset: fire, position: { x, y: 1.02, z }, scale: 0.55 }));
    must(og.vfx.spawn(world, { asset: embers, position: { x, y: 1.2, z }, scale: 0.6 }));
    const light = must(world.spawn({ name: `brazier-light-${i}`, position: { x, y: 1.7, z } }));
    must(world.insert(light, og.PointLight, { color: { r: 1, g: 0.52, b: 0.2 }, intensity: 140, distance: 13, radius: 0.25, castShadow: i < 2 }));
    const crackle = must(world.spawn({ name: `brazier-sound-${i}`, position: { x, y: 1.1, z } }));
    must(world.insert(crackle, og.AudioSource, { sound: sounds.fire, loop: true, playing: true, spatial: true, volume: 0.55, refDistance: 1.5, maxDistance: 18 }));
  });
}

/** Crates and barrels: dynamic bodies a blow or a falling body knocks over. */
function clutter(world: World): void {
  const crates: [number, number, number, number][] = [[-9.4, 0, -4.2, 0.2], [-9.4, 0, -3.1, -0.1], [-9.3, 0.48, -3.6, 0.6], [8.8, 0, 2.6, 0.4], [9.3, 0, 3.6, -0.3]];
  crates.forEach(([x, y, z, r], i) => {
    const e = model(world, "crate", `crate-${i}`, { x, y: y + 0.01, z }, 1.4, r);
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 18, linearDamping: 0.2, angularDamping: 0.4 }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: 0.82, y: 0.35, z: 0.41 }, offset: { x: 0, y: 0.17, z: 0 }, layers: PROPS, friction: 0.8 }));
  });
  const barrels: [number, number][] = [[-8.9, -2.2], [9.4, 1.4], [8.6, 4.6], [-2.2, 9.6], [-1.4, 9.8], [-9.6, 5.4]];
  barrels.forEach(([x, z], i) => {
    const e = model(world, "barrel", `barrel-${i}`, { x, y: 0.01, z }, 1.05, i * 0.9);
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 30, linearDamping: 0.2, angularDamping: 0.5 }));
    must(world.insert(e, og.Collider, { shape: "cylinder", radius: 0.32, height: 0.93, offset: { x: 0, y: 0.465, z: 0 }, layers: PROPS, friction: 0.8 }));
  });
  // Lanterns hang by the gate.
  for (const x of [-2.4, 2.4]) {
    model(world, "lantern", `lantern-${x}`, { x, y: 3.3, z: -HALF + 0.25 }, 1.6);
    const light = must(world.spawn({ name: `lantern-light-${x}`, position: { x, y: 3.55, z: -HALF + 0.45 } }));
    must(world.insert(light, og.PointLight, { color: { r: 1, g: 0.62, b: 0.3 }, intensity: 30, distance: 7, radius: 0.08 }));
  }
}

/** The dusk sun, the drifting ash and ground mist, the wind. */
function air(world: World, sounds: { wind: Sound }): void {
  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: 0.5, y: -0.4, z: -0.77 }) }));
  must(world.insert(sun, og.DirectionalLight, { intensity: 1.6, color: { r: 1, g: 0.78, b: 0.6 }, castShadow: true, shadowDistance: 60, angularRadius: 0.4 }));
  // The rim: a cold moon low behind the fight (from the gate, towards the camera's side) lines every silhouette against the walls.
  const moon = must(world.spawn({ name: "moon", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.25, y: -0.45, z: 0.86 }) }));
  must(world.insert(moon, og.DirectionalLight, { intensity: 1.4, color: { r: 0.55, g: 0.68, b: 1 } }));
  // The key: a soft warm light high over the yard's centre, where the fight is, so the fighters read against the dark flags.
  const key = { x: 3, y: 8, z: 5 };
  const lamp = must(world.spawn({ name: "key-light", position: key, quaternion: og.transform.lookAt(key, { x: 0, y: 0, z: -1 }) }));
  must(world.insert(lamp, og.SpotLight, { color: { r: 1, g: 0.86, b: 0.7 }, intensity: 900, distance: 22, angle: 0.62, penumbra: 0.7, radius: 0.6, castShadow: true }));
  const fog = must(og.load.vfx(world, "base/vfx/cinematic-realism/ground-fog"));
  // Mist lies at the walls' feet, not over the fight.
  for (const [x, z] of [[-9, -3], [9, 4], [0, -9.5], [-6, 9]] as const) must(og.vfx.spawn(world, { asset: fog, position: { x, y: 0.05, z }, scale: 1.1 }));
  const wind = must(world.spawn({ name: "wind" }));
  must(world.insert(wind, og.AudioSource, { sound: sounds.wind, loop: true, playing: true, volume: 0.35 }));
}

/** Build the courtyard. */
export function buildCourtyard(world: World): void {
  const s = surfaces(world);
  floor(world, s);
  stains(world);
  rubble(world, s);
  walls(world, s);
  colonnade(world);
  const sound = (id: string) => must(og.load.sound(world, `base/sounds/${id}`));
  braziers(world, { fire: sound("fire-loop") });
  clutter(world);
  air(world, { wind: sound("wind-loop") });
}
