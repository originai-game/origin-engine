// The Phase 2 core round's cases on the host named by --host (node: the
// napi addon, a dev build; web: the wasm module outside a browser, a release
// build; publish: the publish wasm), one --case per process. Prints JSON.
//
//   bun tests/support/core-round.ts --host node|web|publish --case <name>
//
// Cases:
//   rng         tests/fixtures/rng-readonly: a fork from og.Rng declared in
//               reads only, and one declared in writes, on tick 1
//   procgen     og.procgen's generators and og.Rng's weighted and permutation
//               draws, each as an FNV-1a hash of its output (floats as f32)
//   audioEvents og.audio.createSound and og.AudioEvent's seeded picks (--seed)

import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";
import { og, type BuildingDesc, type BuildingResult, type BuildingRoof, type CaveDesc, type FractureDesc, type ModularDesc, type PlaceDesc, type PlaceEdit, type WfcOverlapDesc, type RoomGraphDesc, type PlantDesc, type PlantMeshPart, type Sound, type TerrainDesc, type TerrainVolume } from "@origingame/engine";
import { createEngine, type Engine, type GameToken } from "../../src/runtime.ts";
import { readConfig } from "../../shell/page.ts";

const argv = process.argv.slice(2);
const opt = (name: string) => argv[argv.indexOf(name) + 1] ?? "";
const host = opt("--host");
const which = opt("--case");
const pkg = join(dirname(fileURLToPath(import.meta.url)), "..", "..");
if (host === "node") {
  (await import("../../src/node/index.ts")).loadNativeHost();
} else {
  const dir = host === "publish" ? "web-publish" : "web";
  const { loadWebHost } = await import("../../src/web/host.ts");
  const glue = await import(join(pkg, "dist", dir, "origin-engine.js"));
  await loadWebHost(glue, readFileSync(join(pkg, "dist", dir, "origin-engine_bg.wasm")));
}

function start(game: unknown): Engine {
  const r = createEngine(game as GameToken);
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

const out: Record<string, unknown> = { host, case: which };

/** FNV-1a over a byte sequence, as 16 hex digits (og-core's `hash_bytes`). */
const fnv = (bytes: Iterable<number>): string => {
  let h = 0xcbf29ce484222325n;
  for (const b of bytes) h = BigInt.asUintN(64, (h ^ BigInt(b)) * 0x100000001b3n);
  return h.toString(16).padStart(16, "0");
};

if (which === "startup") {
  const game = og.game({}) as unknown as GameToken;
  // Exercise the exported page's JSON boundary, not only createEngine's
  // typed input. Dropping an object here silently boots with GameDesc defaults.
  const config = (project: unknown) => readConfig({
    getElementById: () => ({ textContent: JSON.stringify({ project }) }),
  } as unknown as Document).project!;
  const project = config({ tick: 30, seed: 83, saveVersion: 4, profile: "3d" });
  const created = createEngine(game, { project });
  if (!created.ok) throw new Error(created.reason);
  const engine = created.value;
  engine.advance(15);
  out.time = JSON.parse(JSON.stringify(engine.world.resource(og.Time)));
  out.rng = JSON.parse(JSON.stringify(engine.world.resource(og.Rng)));
  const saved = engine.world.snapshot();
  if (!saved.ok) throw new Error(saved.reason);
  const defaults = start(og.game({}));
  out.defaults = JSON.parse(JSON.stringify(defaults.world.resource(og.Time)));
  out.oldSave = defaults.world.restore(saved.value);
  const replay = createEngine(game, { project, seed: 197 });
  if (!replay.ok) throw new Error(replay.reason);
  out.override = JSON.parse(JSON.stringify(replay.value.world.resource(og.Rng)));
  out.conflicts = [
    og.game({ tick: 45 }), og.game({ seed: 84 }), og.game({ saveVersion: 5 }),
  ].map((game) => {
    const result = createEngine(game as unknown as GameToken, { project });
    if (result.ok) { result.value.destroy(); throw new Error("conflicting project startup accepted"); }
    return result.reason;
  });
  out.invalid = [
    "type project\n---\ntick 30", null,
    { tick: 0 }, { tick: 241 }, { tick: 30.5 }, { seed: -1 }, { seed: 4294967296 },
    { saveVersion: 0 }, { unknown: 1 }, { flow: { dialogue: "x", unknown: true } }, { tick: null },
  ].map((project) => {
    const result = createEngine(game, { project: config(project) });
    if (result.ok) { result.value.destroy(); throw new Error(`invalid project startup accepted: ${JSON.stringify(project)}`); }
    return result.reason;
  });
  defaults.destroy();
  replay.value.destroy();
  engine.destroy();
  // The split modules these games loaded.
  if (host === "publish") out.modules = [];
} else if (which === "rng") {
  const { default: game, Repro } = await import("../fixtures/rng-readonly/src/main.ts");
  const engine = start(game);
  const advanced = engine.advance(3);
  const r = engine.world.resource(Repro);
  const rng = engine.world.resource(og.Rng);
  Object.assign(out, {
    advanced,
    repro: r.ok ? { ...r.value } : r.reason,
    rng: rng.ok ? { seed: rng.value.seed, state: rng.value.state } : rng.reason,
    hash: host === "publish" ? "" : engine.hash(),
  });
} else if (which === "audioEvents") {
  // og.audio.createSound and og.AudioEvent: four tones made from TypeScript,
  // an event triggered every fourth tick, its picks recorded per play; run
  // with --seed (the world's seed).
  const seed = Number(opt("--seed") || "1");
  const engine = start(og.game({ tick: 60, seed }));
  const w = engine.world;
  const sounds: Sound[] = [];
  for (let k = 0; k < 4; k++) {
    const samples = new Float32Array(2400);
    for (let i = 0; i < samples.length; i++) samples[i] = 0.2 * Math.sin((2 * Math.PI * (300 + 100 * k) * i) / 48000);
    const s = og.audio.createSound(w, { samples, rate: 48000, channels: 1 });
    if (!s.ok) throw new Error(s.reason);
    sounds.push(s.value);
  }
  out.info = og.load.soundInfo(w, sounds[0]!);
  out.refused = og.audio.createSound(w, { samples: new Float32Array(3), channels: 2 });
  const e = w.spawn({ name: "steps" });
  if (!e.ok) throw new Error(e.reason);
  const ins = w.insert(e.value, og.AudioEvent, { sounds, weights: [1, 2, 1, 0.5], pitchJitter: 2, volumeJitter: 3, cooldown: 0.05 });
  if (!ins.ok) throw new Error(ins.reason);
  const picks: number[] = [];
  for (let t = 1; t <= 120; t++) {
    if (t % 2 === 1) {
      const ev = w.get(e.value, og.AudioEvent);
      if (!ev.ok) throw new Error(ev.reason);
      w.set(e.value, og.AudioEvent, { ...(ev.value as object), trigger: true });
    }
    const before = (w.get(e.value, og.AudioEvent) as { value: { played: number } }).value.played;
    engine.advance(1);
    const ev = (w.get(e.value, og.AudioEvent) as { value: { played: number; index: number; trigger: boolean } }).value;
    if (ev.trigger) throw new Error("the trigger was not cleared");
    if (ev.played !== before) picks.push(ev.index);
  }
  out.picks = picks;
  out.hash = engine.hash();
} else if (which === "procgen") {
  type Noise = { seed: number; frequency: number; amplitude?: number };
  type PlacePin = Omit<PlaceDesc, "heights" | "fields"> & { heights: Noise; fields: Noise[]; columns: number; rows: number; halo: number; spacingX: number; spacingZ: number; startX: number; startZ: number };
  // One scenario for repeatability and cross-host comparisons. Only the
  // independent og.Rng vectors remain pinned in core.test.ts; generated
  // worlds need not match older engine versions.
  const pin = JSON.parse(readFileSync(join(pkg, "..", "..", "tests", "fixtures", "procgen-pin.json"), "utf8")) as {
    noise: { seed: number; octaves: number; frequency: number; grid: { width: number; height: number; x: number; y: number; step: number; z: number } };
    poisson: { seed: number; width: number; height: number; radius: number; attempts: number; maxPoints: number };
    bsp: { seed: number };
    place: PlacePin;
    placeEdits: PlaceEdit[];
    heightmap: { generated: TerrainDesc; tiled: TerrainDesc; processed: TerrainDesc; edited: TerrainDesc };
    terrainVolume: { subdivide: number; step: number; volumes: TerrainVolume[] };
    plants: PlantDesc[];
    fracture: FractureDesc;
    wfc: {
      seed: number; width: number; height: number; wrap: boolean; attempts: number; tiles: { weight: number; sockets: [number, number, number, number]; rotations: boolean }[];
      chunked: { seed: number; width: number; height: number; chunk: number; attempts: number };
    };
    caves: CaveDesc;
    roomGraph: Omit<RoomGraphDesc, "prefabs"> & { prefabs: { width: number; height: number; cells: number[]; weight: number }[] };
    overlap: Omit<WfcOverlapDesc, "sample"> & { sample: number[] };
    building: {
      ground: Noise & { columns: number; rows: number; spacing: number; startX: number; startZ: number };
      roofs: Partial<BuildingRoof>[];
      desc: Omit<BuildingDesc, "ground" | "roof">;
    };
    modular: { upper: { seed: number }; desc: Omit<ModularDesc, "width" | "depth" | "levels" | "cells" | "turns"> };
  };
  const f32s = (v: ArrayLike<number>) =>
    v instanceof Float32Array
      ? new Uint8Array(v.buffer, v.byteOffset, v.byteLength)
      : new Uint8Array(new Float32Array(v).buffer);
  const u32s = (v: ArrayLike<number>) =>
    v instanceof Uint32Array
      ? new Uint8Array(v.buffer, v.byteOffset, v.byteLength)
      : new Uint8Array(new Uint32Array(v).buffer);
  const must = <T>(r: { ok: true; value: T } | { ok: false; reason: string }): T => {
    if (!r.ok) throw new Error(r.reason);
    return r.value;
  };
  const grid = (kind: "perlin" | "simplex", threeD: boolean) =>
    must(og.procgen.noiseGrid({
      noise: { seed: pin.noise.seed, kind, octaves: pin.noise.octaves, frequency: pin.noise.frequency, threeD },
      ...pin.noise.grid,
    }));
  const wfcTiles = pin.wfc.tiles.map((t) => ({ weight: t.weight, up: t.sockets[0], right: t.sockets[1], down: t.sockets[2], left: t.sockets[3], rotations: t.rotations }));
  const wfc = must(
    og.procgen.wfc({
      seed: pin.wfc.seed, width: pin.wfc.width, height: pin.wfc.height, wrap: pin.wfc.wrap, attempts: pin.wfc.attempts, tiles: wfcTiles,
    }),
  );
  // The 2D generators: caves at a chunk's offset, a room graph with two
  // locks, the overlapping model solved in chunks with a fixed cell, and the
  // simple tiled model solved in chunks.
  const wfcChunked = must(og.procgen.wfc({ ...pin.wfc.chunked, tiles: wfcTiles }));
  const caves = must(og.procgen.caves(pin.caves));
  const rooms = must(og.procgen.roomGraph({
    ...pin.roomGraph,
    prefabs: pin.roomGraph.prefabs.map((p) => ({ ...p, cells: new Uint8Array(p.cells) })),
  }));
  const overlap = must(og.procgen.wfcOverlap({ ...pin.overlap, sample: new Uint32Array(pin.overlap.sample) }));
  if (caves.sizes.length < 2 || rooms.doors.length !== 2 || !rooms.solvable || overlap.patterns < 4) {
    throw new Error("the 2D pin must find several cave regions, two doors in a solvable room graph and several patterns");
  }
  const poisson = must(og.procgen.poissonDisk({ ...pin.poisson }));
  // Rule-based placement over noise fields on a haloed lattice tile: every
  // stage (density bands, variable radius, priority and footprint,
  // clusters, exclusions, alignment) and the 32-byte instances.
  const lattice = (n: Noise): Float32Array => {
    const { columns, rows, halo, spacingX, spacingZ, startX, startZ } = pin.place;
    return must(og.procgen.noiseGrid({
      noise: { seed: n.seed, kind: "perlin", octaves: 3, frequency: n.frequency },
      width: columns + 2 * halo, height: rows + 2 * halo, x: (startX - halo) * spacingX, y: (startZ - halo) * spacingZ, step: spacingX,
    })).map((v) => v * (n.amplitude ?? 1));
  };
  const { heights: heightNoise, fields: fieldNoise, ...place } = pin.place;
  const placed = must(og.procgen.place({
    ...place,
    heights: lattice(heightNoise),
    fields: Float32Array.from(fieldNoise.flatMap((n) => Array.from(lattice(n)))),
  }));
  if (placed.count < 50 || placed.instances.length !== placed.count * 32) throw new Error("the place pin must place 32-byte instances");
  // The same layers with hand edits: an erased clearing, rocks kept to a
  // strip, and a pin that clears its kind along a path and around it.
  const edited = must(og.procgen.place({
    ...place,
    heights: lattice(heightNoise),
    fields: Float32Array.from(fieldNoise.flatMap((n) => Array.from(lattice(n)))),
    edits: pin.placeEdits,
  }));
  if (edited.count === 0 || edited.count >= placed.count) throw new Error("the place edits pin must erase copies and pin one");
  // The terrain generator og cook shares: noise, island mask, erosion,
  // thermal, terraces, shore, rivers and biomes; then the same stages over
  // that field as authored heights, with a border kept and a channel carved.
  const generated = must(og.procgen.heightmap(pin.heightmap.generated));
  const processed = must(og.procgen.heightmap(pin.heightmap.processed, generated.heights));
  if (!generated.control || !(generated.riverLength > 0) || !(processed.riverLength > 0)) {
    throw new Error("the heightmap pin must paint biomes and carve rivers in both passes");
  }
  // A tiled world: drainage over the macro map, detail on 2 x 2 tiles,
  // joined and one tile on its own.
  const tiled = must(og.procgen.heightmap(pin.heightmap.tiled));
  const tile = must(og.procgen.terrainTile(pin.heightmap.tiled, 1, 0));
  if (tiled.columns !== 65 || !tiled.control || tile.columns !== 33 || !(tiled.riverLength > 0)) {
    throw new Error("the tiled pin must join 2 x 2 tiles of 33 samples with biomes and rivers");
  }
  // Edit layers over the generated heights: every op, masks, paint after
  // the materials and a hole partly filled again.
  const sculpted = must(og.procgen.heightmap(pin.heightmap.edited, generated.heights));
  if (!sculpted.control || !sculpted.holes || !sculpted.holes.includes(1)) {
    throw new Error("the edited heightmap pin must paint and cut holes");
  }
  // Caves, a cave field and an arch carved into the generated heights: the
  // mesh and the terrain's hole mask.
  const g = pin.heightmap.generated as unknown as { size: { x: number; y: number }; columns: number; rows: number };
  const carved = must(og.procgen.terrainVolume({
    size: g.size, columns: g.columns, rows: g.rows, heights: generated.heights,
    subdivide: pin.terrainVolume.subdivide, step: pin.terrainVolume.step, volumes: pin.terrainVolume.volumes,
  }));
  if (carved.cut === 0 || carved.indices.length === 0) throw new Error("the terrain volume pin must carve the terrain");
  // A building's meshes, colliders, walkable floors, pieces, rooms and doors.
  const buildingBytes = (b: BuildingResult): number[] => [
    ...b.parts.flatMap((p) => [...new TextEncoder().encode(p.label), ...f32s(p.mesh.positions), ...f32s(p.mesh.normals), ...f32s(p.mesh.uvs), ...u32s(p.mesh.indices)]),
    ...f32s(b.collision.positions), ...u32s(b.collision.indices), ...f32s(b.walkable.positions), ...u32s(b.walkable.indices),
    ...b.pieces.flatMap((p) => [...u32s([p.kind, p.storey]), ...f32s([p.position.x, p.position.y, p.position.z, p.yaw, p.width, p.height])]),
    ...b.rooms.flatMap((r) => [...u32s([r.storey, r.room]), ...new TextEncoder().encode(r.role), ...f32s([r.floor, ...r.polygon.flatMap((q) => [q.x, q.y])])]),
    ...b.doors.flatMap((d) => [...u32s([d.storey, d.a, d.b]), ...f32s([d.position.x, d.position.y, d.position.z, d.width])]),
    ...f32s([b.floor, b.top]),
  ];
  // One on a slope under every roof kind.
  const bg = pin.building.ground;
  const buildingGround = {
    spacingX: bg.spacing, spacingZ: bg.spacing, startX: bg.startX, startZ: bg.startZ, columns: bg.columns, rows: bg.rows,
    heights: must(og.procgen.noiseGrid({
      noise: { seed: bg.seed, kind: "perlin", octaves: 3, frequency: bg.frequency },
      width: bg.columns, height: bg.rows, x: bg.startX * bg.spacing, y: bg.startZ * bg.spacing, step: bg.spacing,
    })).map((v) => v * (bg.amplitude ?? 1)),
  };
  const buildings = pin.building.roofs.map((roof) => {
    const b = must(og.procgen.building({ ...pin.building.desc, ground: buildingGround, roof } as BuildingDesc));
    if (b.rooms.length !== 15 || b.doors.length < 15 || b.walkable.indices.length === 0 || b.collision.indices.length === 0) {
      throw new Error("the building pin must plan every storey's rooms, join them and make colliders and floors");
    }
    if (!b.pieces.some((p) => p.kind === 5) || !b.pieces.some((p) => p.kind === 8)) {
      throw new Error("the building pin must furnish its rooms");
    }
    return buildingBytes(b);
  });
  // A round tower of stones, its stairs winding round a post and round an
  // open middle.
  const winding = [{ newel: 0.3 }, { newel: 1.6, open: true, turn: "counterclockwise" as const }].map((spiral) => {
    const b = must(og.procgen.building({
      ...pin.building.desc,
      footprint: Array.from({ length: 16 }, (_, i) => {
        const a = (Math.PI * (2 * i - 1)) / 16;
        return { x: Math.round(3700 * Math.sin(a)) / 1000, y: Math.round(3700 * Math.cos(a)) / 1000 };
      }),
      storeys: [0, 0.2, 0.2].map((slab) => ({ height: 3.2, inset: 0, slab })),
      stonework: { masonry: { course: 0.4, length: 0.8 } }, wall: 0.6, facades: [], uses: [], roof: { kind: "flat" },
      interior: { rooms: [1], partition: 0.12, door: 2, loops: 0, furnish: [], stairs: { room: 0, spiral } },
    } as unknown as BuildingDesc));
    if (!b.parts.some((p) => p.label === "stairs")) throw new Error("the tower pin must lay its stairs");
    return buildingBytes(b);
  });
  // A gear train and a rack in their plate, with a bearing and a bolt.
  const machine = must(og.procgen.machine({
    shafts: [{}, {}, {}], fit: 0.0002, backlash: 0.0001,
    gears: [{ shaft: 0, teeth: 20 }, { shaft: 1, teeth: 47 }, { shaft: 2, teeth: 31 }],
    meshes: [{ a: 0, b: 1, angle: 37 }, { a: 1, b: 2, angle: -20 }], racks: [{ gear: 2, angle: 25, min: -0.05, guide: { plate: 0, length: 0.03 } }],
    bearings: [{ shaft: 1, at: 0.01 }],
    plates: [{ at: 0.01, outline: [{ x: -0.2, y: -0.2 }, { x: 0.4, y: -0.2 }, { x: 0.4, y: 0.3 }, { x: -0.2, y: 0.3 }] }],
    bolts: [{ at: { x: -0.15, y: 0.1 }, plates: [0] }],
  }));
  if (machine.rotors.length !== 3 || machine.sliders.length !== 1 || machine.frame.length !== 5) throw new Error("the machine pin must turn three shafts and slide a rack in a plate, rings, balls, a bolt and a guide");
  const machineBytes = [
    ...f32s(machine.rotors.flatMap((r) => [r.position.x, r.position.y, r.speed])),
    ...f32s(machine.sliders.flatMap((s) => [s.position.x, s.position.y, s.axis.x, s.axis.y, s.speed, s.min, s.max])),
    ...[...[...machine.rotors, ...machine.sliders].flatMap((r) => r.parts), ...machine.frame].flatMap((p) => [...new TextEncoder().encode(p.label), ...f32s(p.mesh.positions), ...f32s(p.mesh.normals), ...u32s(p.mesh.indices)]),
  ];
  // A pipe over a wall, held from the floor, and one that keeps clear of it.
  const pipesDesc = {
    max: { x: 3, y: 2, z: 2 }, obstacles: [
      { position: { x: 1.5, y: -0.1, z: 1 }, size: { x: 3, y: 0.2, z: 2 }, holds: true },
      { position: { x: 1.5, y: 0.5, z: 1 }, quaternion: { x: 0, y: 0.1, z: 0, w: Math.sqrt(0.99) }, size: { x: 0.2, y: 1, z: 1.6 }, clear: 0.1 },
    ],
    runs: [1, 1.3].map((z) => ({ from: { at: { x: 0.3, y: 0, z } }, to: { at: { x: 2.7, y: 0.4, z }, out: { x: -1, y: 0, z: 0 } }, spacing: 1.5 })),
    reach: 2,
  };
  const pipes = must(og.procgen.pipes(pipesDesc));
  if (pipes.runs.length !== 2 || pipes.runs.some((r) => r.way.length < 4 || r.supports.length === 0 || r.parts.length !== 2)) throw new Error("the pipes pin must bend two runs round a wall and hold them");
  const pipeBytes = pipes.runs.flatMap((r) => [
    ...f32s([...r.way, ...r.supports.flatMap((s) => [s.at, s.foot])].flatMap((p) => [p.x, p.y, p.z])), ...f32s([r.length]),
    ...r.parts.flatMap((p) => [...new TextEncoder().encode(p.label), ...f32s(p.mesh.positions), ...f32s(p.mesh.normals), ...u32s(p.mesh.indices)]),
  ]);
  // A modular kit over two stacked BSP levels joined by a flight: the
  // first room cell over a room cell, with a room cell ahead below, becomes
  // the flight's foot.
  const lower = must(og.procgen.bsp({ seed: pin.bsp.seed }));
  const upper = must(og.procgen.bsp({ seed: pin.modular.upper.seed }));
  const [kw, kd] = [48, 32];
  const cells = new Uint8Array(kw * kd * 2);
  cells.set(lower.cells, 0);
  cells.set(upper.cells, kw * kd);
  const foot = Array.from(lower.cells).findIndex((v, i) => v === 1 && i + kw < kw * kd && lower.cells[i + kw] === 1 && upper.cells[i] === 1);
  if (foot < 0) throw new Error("the modular pin's levels must overlap at a room");
  cells[foot] = 9;
  const kit = must(og.procgen.modular({ ...pin.modular.desc, width: kw, depth: kd, levels: 2, cells, turns: new Uint8Array(0) } as ModularDesc));
  const placedAt = new Set(kit.pieces.map((p) => p.at));
  if (placedAt.size !== 7 || kit.walkable.indices.length === 0 || kit.collision.indices.length === 0) {
    throw new Error("the modular pin must place every kind of piece and make colliders and floors");
  }
  const modularBytes = [
    ...kit.pieces.flatMap((p) => [...new TextEncoder().encode(p.at), ...u32s([p.kind, p.turns, p.level, p.x, p.z]), ...f32s([p.position.x, p.position.y, p.position.z, p.yaw])]),
    ...kit.parts.flatMap((p) => [...new TextEncoder().encode(p.label), ...f32s(p.mesh.positions), ...f32s(p.mesh.normals), ...f32s(p.mesh.uvs), ...u32s(p.mesh.indices)]),
    ...f32s(kit.collision.positions), ...u32s(kit.collision.indices), ...f32s(kit.walkable.positions), ...u32s(kit.walkable.indices),
  ];
  // Plant growth (broadleaf, conifer with flowers) and the Voronoi fracture
  // of a unit cube, every buffer and count in the hash.
  const part = (m: PlantMeshPart) => [
    ...f32s(m.positions), ...f32s(m.normals), ...f32s(m.uvs), ...f32s(m.colors),
    ...u32s(m.indices), ...f32s(m.windPivot), ...f32s(m.windLeaf),
  ];
  const plants = pin.plants.map((desc) => {
    const p = must(og.procgen.plant(desc));
    if (!p.leaves || p.leafCount === 0) throw new Error("the plant pin must grow leaves");
    return [...part(p.wood), ...part(p.leaves), ...u32s([p.branches, p.leafCount, p.flowerCount])];
  });
  const cube = {
    positions: new Float32Array([-1, -1, -1, 1, -1, -1, 1, 1, -1, -1, 1, -1, -1, -1, 1, 1, -1, 1, 1, 1, 1, -1, 1, 1]),
    indices: new Uint32Array([0, 2, 1, 0, 3, 2, 4, 5, 6, 4, 6, 7, 0, 1, 5, 0, 5, 4, 3, 7, 6, 3, 6, 2, 0, 4, 7, 0, 7, 3, 1, 2, 6, 1, 6, 5]),
  };
  const fracture = must(og.procgen.fracture({ ...pin.fracture, ...cube }));
  if (fracture.pieces.length < 2 || fracture.bonds.length === 0) throw new Error("the fracture pin must split the cube into bonded pieces");
  const fractureBytes = [
    ...fracture.pieces.flatMap((p) => [
      ...u32s([p.cell]), ...f32s(p.positions), ...f32s(p.normals), ...f32s(p.uvs), ...u32s(p.indices),
      ...f32s([p.volume, p.centroid.x, p.centroid.y, p.centroid.z]),
    ]),
    ...fracture.bonds.flatMap((b) => [...u32s([b.a, b.b]), ...f32s([b.centroid.x, b.centroid.y, b.centroid.z, b.normal.x, b.normal.y, b.normal.z, b.area])]),
  ];
  const engine = start(og.game({ tick: 60, seed: 42 }));
  const rng = must(engine.world.resource(og.Rng));
  const picks = rng.fork("picks");
  const wfcBytes = new Uint8Array(wfc.tiles.length);
  for (let i = 0; i < wfc.tiles.length; i++) wfcBytes[i] = wfc.tiles[i]! * 4 + wfc.rotations[i]!;
  out.hashes = {
    perlin2: fnv(f32s(grid("perlin", false))),
    perlin3: fnv(f32s(grid("perlin", true))),
    simplex2: fnv(f32s(grid("simplex", false))),
    simplex3: fnv(f32s(grid("simplex", true))),
    poisson: fnv(f32s(poisson.flatMap((p) => [p.x, p.y]))),
    place: fnv(placed.instances),
    placeEdited: fnv(edited.instances),
    bsp: fnv(must(og.procgen.bsp({ seed: pin.bsp.seed })).cells),
    wfc: fnv(wfcBytes),
    wfcChunked: fnv(u32s(Array.from(wfcChunked.tiles, (t, i) => t * 4 + wfcChunked.rotations[i]!))),
    caves: fnv([...caves.cells, ...u32s(caves.regions), ...u32s(caves.sizes)]),
    roomGraph: fnv([
      ...rooms.cells, ...u32s(rooms.order), ...u32s([rooms.attempt]),
      ...u32s(rooms.rooms.flatMap((r) => [r.prefab, r.x, r.y, r.width, r.height])),
      ...u32s(rooms.doors.flatMap((d) => [d.edge, d.x, d.y, d.lock])),
    ]),
    overlap: fnv([...u32s(overlap.values), ...u32s([overlap.patterns, overlap.attempt])]),
    heightmap: fnv(f32s(generated.heights)),
    heightmapControl: fnv(generated.control ?? []),
    heightmapRivers: fnv(f32s([generated.riverLength, processed.riverLength])),
    heightmapProcessed: fnv(f32s(processed.heights)),
    heightmapTiled: fnv([...f32s(tiled.heights), ...(tiled.control ?? [])]),
    terrainTile: fnv([...f32s(tile.heights), ...(tile.control ?? [])]),
    heightmapEdited: fnv([...f32s(sculpted.heights), ...(sculpted.control ?? []), ...(sculpted.holes ?? [])]),
    terrainVolume: fnv([...f32s(carved.positions), ...f32s(carved.normals), ...u32s(carved.indices), ...carved.holes, ...u32s([carved.cut])]),
    building: fnv(buildings.flat()),
    windingStairs: fnv(winding.flat()),
    machine: fnv(machineBytes),
    pipes: fnv(pipeBytes),
    modular: fnv(modularBytes),
    plantBroadleaf: fnv(plants[0]!),
    plantConifer: fnv(plants[1]!),
    fracture: fnv(fractureBytes),
    weighted: fnv(Array.from({ length: 64 }, () => picks.weighted([1, 0, 3, 0.5]))),
    permutation: fnv(u32s(picks.permutation(32))),
    mainWeighted: rng.weighted([0, 0, 1]),
  };
  out.noise = must(og.procgen.noise({ seed: 7, kind: "simplex", octaves: 3 }, 0.37, -1.2, 0));
  out.refused = og.procgen.bsp({ width: 0 });
  out.hash = engine.hash();
} else {
  throw new Error(`unknown --case ${which}`);
}
console.log(JSON.stringify(out));
