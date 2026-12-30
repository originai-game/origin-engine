// Breakable masonry (og.destruction: brick, concrete, glass) and landing
// grain scatters (og.SoundScatter). An explosion blasts the brick wall, a
// point blow drops the cast pillar onto its stump, and a hurled stone
// shatters the ward-glass; no chunk falls through the flagstones.
import { defineResource, defineSystem, MATERIAL_BRICK, MATERIAL_CONCRETE, MATERIAL_GLASS, og, u32, type CommandHandler, type Destructible, type Entity, type Vector3, type World } from "@origingame/engine";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const LAYER_WORLD = 1;
const SURFACE_STONE = 1;

const PIECES = {
  "brick-wall": { model: "base/props/wall", at: { x: -4.5, y: 0, z: -8.5 } },
  "cast-pillar": { model: "base/props/pillar", at: { x: 6, y: 0, z: 6.5 } },
  "ward-glass": { model: "base/props/pane", at: { x: -6, y: 0.4, z: 6.5 } },
} as const;
type Piece = keyof typeof PIECES;
const NAMES = Object.keys(PIECES) as Piece[];

const QUAKE = { radius: 1.5, innerRadius: 0.8, damage: 6000, impulse: 2500 } as const;
const BLOW = { radius: 0.5, innerRadius: 0.25, amount: 8000, impulse: 600 } as const;
const STONE = { mass: 6, radius: 0.15, speed: 14, from: 3 } as const;
const LOAD = { mass: 30_000, size: 1, top: 2.4 } as const;
const FLOOR = { top: 0, half: 12 } as const;
const RUBBLE_PENDING = 28;
const SCATTERS = { "masonry-rubble": "rubble", "masonry-shards": "glass-shard" } as const;

const Masonry = defineResource("Masonry", { fractures: u32(0), quakes: u32(0), blows: u32(0), stones: u32(0) });

function pieceOf(world: World, e: Entity): Piece | null {
  const d = world.has(e, og.Chunk) ? must(world.get(e, og.Chunk)).destructible : e;
  return NAMES.find((n) => world.find(n) === d) ?? null;
}

function quake(world: World, at: Vector3): void {
  must(og.destruction.explode(world, { point: { x: at.x, y: 0.3, z: at.z }, radius: QUAKE.radius, innerRadius: QUAKE.innerRadius, damage: QUAKE.damage, impulse: QUAKE.impulse }));
  must(world.resource(Masonry)).quakes += 1;
}

function blow(world: World, name: Piece): void {
  const p = PIECES[name].at;
  must(og.destruction.damage(world, world.find(name)!, {
    point: { x: p.x, y: p.y + 1.2, z: p.z - 0.25 },
    radius: BLOW.radius,
    innerRadius: BLOW.innerRadius,
    amount: BLOW.amount,
    impulse: { x: 0, y: 0, z: BLOW.impulse },
  }));
  must(world.resource(Masonry)).blows += 1;
  og.assert.reachable("a heavy blow breaks the masonry");
}

function hurl(world: World, name: Piece): void {
  const p = PIECES[name].at;
  const e = must(world.spawn({ name: "hurled-stone", position: { x: p.x, y: p.y + 0.8, z: p.z + STONE.from } }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: STONE.mass, ccd: true }));
  must(world.insert(e, og.Collider, { shape: "sphere", radius: STONE.radius, surfaceTag: SURFACE_STONE }));
  must(world.insert(e, og.Velocity, { linear: { x: 0, y: 1, z: -STONE.speed } }));
  must(world.insert(e, og.Mesh, { geometry: must(og.render.sphereGeometry(world, { radius: STONE.radius })), material: must(og.render.standardMaterial(world, { color: { r: 0.2, g: 0.2, b: 0.22 }, metalness: 1, roughness: 0.4 })), castShadow: true }));
  must(world.resource(Masonry)).stones += 1;
}

/** Lets a block go from `height` above the brick wall's top. */
function load(world: World, height: number): void {
  // Isolate impact damage from the weight of the 30-tonne block.
  must(world.resource(og.Destruction)).contactLoad = 0;
  const p = PIECES["brick-wall"].at;
  const e = must(world.spawn({ name: "load", position: { x: p.x, y: LOAD.top + LOAD.size / 2 + height, z: p.z } }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: LOAD.mass, ccd: true }));
  must(world.insert(e, og.Collider, { shape: "box", size: { x: LOAD.size, y: LOAD.size, z: LOAD.size }, surfaceTag: SURFACE_STONE }));
}

const Masonries = defineSystem(
  "Masonries",
  { reads: [og.Fractured, og.Chunk], writes: [Masonry, og.SoundScatter, og.Transform] },
  (_q, _time, world) => {
    const m = must(world.resource(Masonry));
    const broke = new Map<Piece, { chunks: number; at: Vector3 }>();
    for (const f of world.events(og.Fractured)) {
      const piece = pieceOf(world, f.entity);
      if (piece === null) continue;
      m.fractures += 1;
      if (piece === "brick-wall") og.assert.reachable("the brick wall breaks");
      if (piece === "cast-pillar") og.assert.reachable("the cast pillar breaks");
      if (piece === "ward-glass") og.assert.reachable("the ward-glass shatters");
      const seen = broke.get(piece);
      broke.set(piece, { chunks: (seen?.chunks ?? 0) + f.chunks, at: f.point });
    }
    for (const [piece, { chunks, at }] of broke) {
      const scatter = world.find(piece === "ward-glass" ? "masonry-shards" : "masonry-rubble")!;
      must(world.set(scatter, og.Transform, { position: at }));
      must(world.set(scatter, og.SoundScatter, { burst: Math.min(RUBBLE_PENDING, must(world.get(scatter, og.SoundScatter)).burst + chunks) }));
    }
  },
);

const Flagstones = defineSystem(
  "Flagstones",
  { reads: [og.Chunk, og.Transform] },
  (q, _time, world) => {
    let lowest = Infinity;
    for (const a of q.archetypes()) {
      for (let i = 0; i < a.count; i++) {
        const mw = must(og.transform.matrixWorld(world, a.entity(i) as Entity));
        const [x, y, z] = [mw.elements[12], mw.elements[13], mw.elements[14]];
        if (Math.abs(x) < FLOOR.half && Math.abs(z) < FLOOR.half) lowest = Math.min(lowest, y);
      }
    }
    og.assert.always(lowest > FLOOR.top - 0.1, "no chunk falls through the flagstones", { lowest });
  },
);

const commands: Record<string, CommandHandler> = {
  deck: (world) => {
    const model = must(og.load.gltf(world, "base/props/deck"));
    const e = must(world.instantiate(model, { name: "deck", position: { x: 0, y: 0, z: 0 } }));
    must(world.insert(e, og.Destructible, { density: 350, strength: 32000, impactThreshold: 1e6 }));
  },
  weaken: (world) => {
    must(og.destruction.damage(world, world.find("deck")!, { point: { x: 0, y: 2.8, z: 0 }, radius: 0.1, amount: 1920 }));
  },
  park: (world, [x]) => {
    const e = must(world.spawn({ name: "car", position: { x: Number(x), y: 3.75, z: 0 } }));
    must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: 1500 }));
    must(world.insert(e, og.Collider, { shape: "box", size: { x: 1.5, y: 1.2, z: 3.6 } }));
  },
  reload: (world) => must(world.restore(must(world.snapshot()))),
  load: (world, [height = "0"]) => load(world, Number(height)),
  quake: (world, [x = "0", z = "0"]) => quake(world, { x: Number(x), y: 0, z: Number(z) }),
  blow: (world, [name = "cast-pillar"]) => {
    if (!(name in PIECES)) throw new Error(`no masonry named ${name}`);
    blow(world, name as Piece);
  },
  hurl: (world, [name = "ward-glass"]) => {
    if (!(name in PIECES)) throw new Error(`no masonry named ${name}`);
    hurl(world, name as Piece);
  },
};

function start(world: World): void {
  const floor = must(world.spawn({ name: "floor", position: { x: 0, y: -0.25, z: 0 } }));
  must(world.insert(floor, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 26, height: 0.5, depth: 26 })), material: must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.3, b: 0.32 }, roughness: 0.9 })), receiveShadow: true }));
  must(world.insert(floor, og.Collider, { shape: "box", size: { x: 26, y: 0.5, z: 26 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));

  const material = (kind: number) => must(og.destruction.material(world, kind));
  const settings: Record<Piece, Partial<Destructible>> = {
    "brick-wall": material(MATERIAL_BRICK),
    "cast-pillar": material(MATERIAL_CONCRETE),
    "ward-glass": material(MATERIAL_GLASS),
  };
  for (const name of NAMES) {
    const p = PIECES[name];
    const model = must(og.load.gltf(world, p.model));
    const e = must(world.instantiate(model, { name, position: p.at }));
    must(world.insert(e, og.Destructible, settings[name]));
  }
  for (const [name, takes] of Object.entries(SCATTERS)) {
    const scatter = must(world.spawn({ name }));
    must(world.insert(scatter, og.SoundScatter, { sounds: must(og.load.soundVariants(world, `base/sounds/${takes}`)), burstTime: 0.9, extent: { x: 1.2, y: 0.6, z: 1.2 }, volume: 0.5, volumeJitter: 5, pitchJitter: 3, refDistance: 3, maxDistance: 40, maxVoices: 10 }));
  }
  const plinth = must(world.spawn({ name: "ward-glass-plinth", position: { x: PIECES["ward-glass"].at.x, y: 0.2, z: PIECES["ward-glass"].at.z } }));
  must(world.insert(plinth, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 1.8, height: 0.4, depth: 0.3 })), material: must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.29, b: 0.28 }, roughness: 0.9 })), castShadow: true, receiveShadow: true }));
  must(world.insert(plinth, og.Collider, { shape: "box", size: { x: 1.8, y: 0.4, z: 0.3 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));

  const sun = must(world.spawn({ name: "sun", quaternion: og.transform.lookAt({ x: 0, y: 0, z: 0 }, { x: -0.4, y: -0.7, z: 0.5 }) }));
  must(world.insert(sun, og.DirectionalLight, { color: { r: 1, g: 0.95, b: 0.9 }, intensity: 2 }));
  const cam = must(world.resource(og.Camera));
  cam.position = { x: 0, y: 6, z: 14 };
  cam.quaternion = og.transform.lookAt(cam.position, { x: 0, y: 1, z: 0 });
}

export default og.game({
  tick: 60,
  seed: 1,
  resources: [Masonry],
  systems: [Masonries, Flagstones],
  commands,
  start,
  facts(world: World) {
    const m = must(world.resource(Masonry));
    const info = (name: Piece) => {
      const e = world.find(name);
      const r = e === null ? null : og.destruction.info(world, e);
      return r?.ok ? r.value : null;
    };
    const [wall, pillar, pane] = [info("brick-wall"), info("cast-pillar"), info("ward-glass")];
    const deck = world.find("deck");
    const car = world.find("car");
    const grains = (name: keyof typeof SCATTERS) => must(world.get(world.find(name)!, og.SoundScatter));
    return {
      deckHealth: deck === null ? -1 : must(og.destruction.info(world, deck)).health,
      carHeight: car === null ? -1 : must(world.get(car, og.Transform)).position.y,
      masonryFractures: m.fractures,
      quakes: m.quakes,
      masonryBlows: m.blows,
      wallHealth: wall ? wall.health : -1,
      pillarHealth: pillar ? pillar.health : -1,
      wallAnchored: wall ? wall.anchored : 0,
      pillarAnchored: pillar ? pillar.anchored : 0,
      paneIntact: pane ? pane.intact : -1,
      rubbleGrains: grains("masonry-rubble").emitted,
      shardGrains: grains("masonry-shards").emitted,
      grainsDropped: grains("masonry-rubble").dropped + grains("masonry-shards").dropped,
    };
  },
});
