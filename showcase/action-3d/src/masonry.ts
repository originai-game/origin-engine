// The courtyard's breakable masonry (og.destruction, cooked from content/props'
// fracture blocks): a brick screen wall before the west gate banner, a cast
// pillar and a ward-glass pane on its plinth. The revenant's overhead landing
// beside masonry blasts it (og.destruction.explode); the knight's heavy blow
// breaks what it meets (og.destruction.damage); a stone hurled from the
// battlements shatters the pane by its own impact. No chunk falls through
// the flagstones.
import { defineResource, defineSystem, MATERIAL_BRICK, MATERIAL_CONCRETE, MATERIAL_GLASS, og, u32, type CommandDesc, type CommandHandler, type Destructible, type Entity, type Vector3, type World } from "@origingame/engine";
import { sound } from "./audio.ts";
import { LAYER_WORLD, SURFACE_STONE } from "./courtyard.ts";
import { must } from "./must.ts";
import { overheadLanding } from "./revenant.ts";

/** Where each piece stands (its foot), and its navmesh footprint's half sizes. */
const PIECES = {
  "brick-wall": { model: "base/props/wall", at: { x: -4.5, y: 0, z: -8.5 }, half: { x: 2.5, z: 0.15 }, height: 2.4 },
  "cast-pillar": { model: "base/props/pillar", at: { x: 6, y: 0, z: 6.5 }, half: { x: 0.25, z: 0.25 }, height: 3 },
  "ward-glass": { model: "base/props/pane", at: { x: -6, y: 0.4, z: 6.5 }, half: { x: 0.9, z: 0.15 }, height: 1.6 },
} as const;
type Piece = keyof typeof PIECES;
const NAMES = Object.keys(PIECES) as Piece[];

/** The blast of an overhead landing, the heavy blow, and the hurled stone. */
const QUAKE = { radius: 1.5, innerRadius: 0.8, damage: 6000, impulse: 2500, reach: 2.5 } as const;
const BLOW = { radius: 0.5, innerRadius: 0.25, amount: 8000, impulse: 600 } as const;
const STONE = { mass: 6, radius: 0.15, speed: 14, from: 3 } as const;
/** The flagstones' top and the walls' inner faces. */
const FLOOR = { top: 0, half: 12 } as const;

/** Breaks seen (og.Fractured), quakes, heavy blows on masonry (one a swing; the last one's swing plus one) and stones hurled. */
export const Masonry = defineResource("Masonry", { fractures: u32(0), quakes: u32(0), blows: u32(0), blowSwing: u32(0), stones: u32(0) });

const obstacle = (i: number) => 200 + i;

/** The most grains a scatter still owes: a collapse's pieces land over most of a second, not all at once. */
const RUBBLE_PENDING = 28;

/** The scatters of a break's pieces, by entity name: the sound (content/sounds) each one's grains are takes of. */
const SCATTERS = { "masonry-rubble": "rubble", "masonry-shards": "glass-shard" } as const;

export function startMasonry(world: World): void {
  const dust = must(og.load.emitter(world, "base/fx/dust"));
  const material = (kind: number) => must(og.destruction.material(world, kind));
  const settings: Record<Piece, Partial<Destructible>> = {
    "brick-wall": { ...material(MATERIAL_BRICK), breakFx: dust },
    "cast-pillar": { ...material(MATERIAL_CONCRETE), breakFx: dust },
    "ward-glass": material(MATERIAL_GLASS),
  };
  const r = world.find("revenant-0");
  const nav = r === null ? null : must(world.get(r, og.NavAgent)).nav;
  for (const [i, name] of NAMES.entries()) {
    const p = PIECES[name];
    const model = must(og.load.gltf(world, p.model));
    if (name === "brick-wall") {
      // Dress the outer face only; broken edges keep the cooked mortar and core.
      const face = must(og.load.gltfInfo(world, model)).parts[0]!;
      const repeat = { x: 2, y: 1 };
      must(og.render.updateMaterial(world, face.material, {
        map: must(og.load.texture(world, "base/textures/stone-brick-diff")),
        normalMap: must(og.load.texture(world, "base/textures/stone-brick-nor")),
        mapRepeat: repeat, normalMapRepeat: repeat,
        color: { r: 0.78, g: 0.72, b: 0.66 },
      }));
    }
    const e = must(world.instantiate(model, { name, position: p.at }));
    must(world.insert(e, og.Destructible, settings[name]));
    if (nav !== null) must(og.nav.setObstacle(world, nav, obstacle(i), { min: { x: p.at.x - p.half.x, y: 0, z: p.at.z - p.half.z }, max: { x: p.at.x + p.half.x, y: p.at.y + p.height, z: p.at.z + p.half.z } }));
  }
  // What a break sounds like: its pieces landing. One og.SoundScatter a material, moved to each break
  // and burst by its chunks; every grain is one take of one piece, placed about where it broke.
  for (const [name, takes] of Object.entries(SCATTERS)) {
    const scatter = must(world.spawn({ name }));
    must(world.insert(scatter, og.SoundScatter, { sounds: must(og.load.soundVariants(world, `base/sounds/${takes}`)), burstTime: 0.9, extent: { x: 1.2, y: 0.6, z: 1.2 }, volume: 0.5, volumeJitter: 5, pitchJitter: 3, refDistance: 3, maxDistance: 40, maxVoices: 10 }));
  }
  // The pane's plinth.
  const plinth = must(world.spawn({ name: "ward-glass-plinth", position: { x: PIECES["ward-glass"].at.x, y: 0.2, z: PIECES["ward-glass"].at.z } }));
  must(world.insert(plinth, og.Mesh, { geometry: must(og.render.boxGeometry(world, { width: 1.8, height: 0.4, depth: 0.3 })), material: must(og.render.standardMaterial(world, { color: { r: 0.3, g: 0.29, b: 0.28 }, roughness: 0.9 })), castShadow: true, receiveShadow: true }));
  must(world.insert(plinth, og.Collider, { shape: "box", size: { x: 1.8, y: 0.4, z: 0.3 }, layers: LAYER_WORLD, surfaceTag: SURFACE_STONE }));
}

function pieceOf(world: World, e: Entity): Piece | null {
  const d = world.has(e, og.Chunk) ? must(world.get(e, og.Chunk)).destructible : e;
  return NAMES.find((n) => world.find(n) === d) ?? null;
}

/** An overhead's blast at `at`: what it reaches of the masonry breaks. */
export function quake(world: World, at: Vector3): void {
  must(og.destruction.explode(world, { point: { x: at.x, y: 0.3, z: at.z }, radius: QUAKE.radius, innerRadius: QUAKE.innerRadius, damage: QUAKE.damage, impulse: QUAKE.impulse }));
  must(world.resource(Masonry)).quakes += 1;
}

/** A stone hurled from the battlements at `name`, `STONE.from` metres before its face. */
function hurl(world: World, name: Piece): void {
  const p = PIECES[name].at;
  const e = must(world.spawn({ name: "hurled-stone", position: { x: p.x, y: p.y + 0.8, z: p.z + STONE.from } }));
  must(world.insert(e, og.RigidBody, { kind: "dynamic", mass: STONE.mass, ccd: true }));
  must(world.insert(e, og.Collider, { shape: "sphere", radius: STONE.radius, surfaceTag: SURFACE_STONE }));
  must(world.insert(e, og.Velocity, { linear: { x: 0, y: 1, z: -STONE.speed } }));
  must(world.insert(e, og.Mesh, { geometry: must(og.render.sphereGeometry(world, { radius: STONE.radius })), material: must(og.render.standardMaterial(world, { color: { r: 0.2, g: 0.2, b: 0.22 }, metalness: 1, roughness: 0.4 })), castShadow: true }));
  must(world.resource(Masonry)).stones += 1;
}

export const Masonries = defineSystem(
  "Masonries",
  { reads: [og.HitEvent, og.Fractured, og.Chunk, og.Attack, og.AttackMove], writes: [Masonry, og.Destructible, og.SoundScatter, og.Transform], after: ["RevenantBrain"], state: "session", value: "playing" },
  (_q, _time, world) => {
    const m = must(world.resource(Masonry));
    const k = world.find("knight")!;
    // The overhead lands beside masonry: it blasts where it lands.
    const landed = overheadLanding(world);
    if (landed !== null && NAMES.some((n) => Math.hypot(PIECES[n].at.x - landed.x, PIECES[n].at.z - landed.z) < QUAKE.reach)) {
      quake(world, landed);
      og.assert.reachable("the overhead's landing blasts the masonry");
    }
    // The knight's heavy blow breaks the masonry it meets.
    const heavy = must(world.get(k, og.Attack)).move === world.find("move/heavy");
    for (const hit of world.events(og.HitEvent)) {
      if (hit.owner !== k || hit.hurt !== 0 || !heavy || m.blowSwing === hit.swing + 1) continue;
      const piece = pieceOf(world, hit.target);
      if (piece === null) continue;
      const kt = must(world.get(k, og.Transform)).position;
      const dx = hit.point.x - kt.x;
      const dz = hit.point.z - kt.z;
      const n = Math.max(0.001, Math.hypot(dx, dz));
      must(og.destruction.damage(world, world.find(piece)!, { point: hit.point, radius: BLOW.radius, innerRadius: BLOW.innerRadius, amount: BLOW.amount, impulse: { x: (dx / n) * BLOW.impulse, y: 0, z: (dz / n) * BLOW.impulse } }));
      m.blows += 1;
      m.blowSwing = hit.swing + 1;
      og.assert.reachable("a heavy blow breaks the masonry");
    }
    // A break is hundreds of islands coming loose over a few ticks (one og.Fractured each): it is heard
    // once a piece a tick, and then as its pieces landing, a grain a chunk where the tick's islands broke.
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
      sound(world, "crate-break", 0.7);
      const scatter = world.find(piece === "ward-glass" ? "masonry-shards" : "masonry-rubble")!;
      must(world.set(scatter, og.Transform, { position: at }));
      must(world.set(scatter, og.SoundScatter, { burst: Math.min(RUBBLE_PENDING, must(world.get(scatter, og.SoundScatter)).burst + chunks) }));
    }
  },
);

/** No chunk inside the walls ends a tick under the flagstones (read where it is in the world, through its island's body). */
export const Flagstones = defineSystem(
  "Flagstones",
  { reads: [og.Chunk, og.Transform], state: "session", value: "playing" },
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

export const masonryCommands: Record<string, CommandHandler> = {
  quake: (world, [x = "0", z = "0"]) => quake(world, { x: Number(x), y: 0, z: Number(z) }),
  hurl: (world, [name = "ward-glass"]) => {
    if (!(name in PIECES)) throw new Error(`no masonry named ${name}: ${NAMES.join(", ")}`);
    hurl(world, name as Piece);
  },
};

export const masonryHelp: Record<string, CommandDesc> = {
  quake: { usage: "<x> <z>", doc: "An overhead's blast at (x, z) on the flagstones." },
  hurl: { usage: "[masonry]", doc: "Hurl an iron stone from the battlements at a piece of masonry (the ward-glass by default)." },
};

export function masonryFacts(world: World) {
  const m = must(world.resource(Masonry));
  const info = (name: Piece) => {
    const e = world.find(name);
    const r = e === null ? null : og.destruction.info(world, e);
    return r?.ok ? r.value : null;
  };
  const [wall, pillar, pane] = [info("brick-wall"), info("cast-pillar"), info("ward-glass")];
  const grains = (name: keyof typeof SCATTERS) => must(world.get(world.find(name)!, og.SoundScatter));
  return {
    masonryFractures: m.fractures,
    quakes: m.quakes,
    masonryBlows: m.blows,
    wallHealth: wall ? wall.health : -1,
    pillarHealth: pillar ? pillar.health : -1,
    wallAnchored: wall ? wall.anchored : 0,
    pillarAnchored: pillar ? pillar.anchored : 0,
    paneIntact: pane ? pane.intact : -1,
    // The pieces heard landing so far, and those the scatters' voice budgets dropped.
    rubbleGrains: grains("masonry-rubble").emitted,
    shardGrains: grains("masonry-shards").emitted,
    grainsDropped: grains("masonry-rubble").dropped + grains("masonry-shards").dropped,
  };
}
