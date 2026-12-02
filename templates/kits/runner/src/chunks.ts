import {
  og,
  defineComponent,
  f32,
  u32,
  type Entity,
  type Vector3,
  type World,
} from "@origingame/engine";
import { must } from "./kit-support.ts";

type PrefabAsset = Extract<ReturnType<typeof og.load.prefab>, { ok: true }>["value"];

export function liveChunkMembers(
  world: World,
  r: { readonly minEntityId: number; readonly nextEntityId: number },
): Entity[] {
  const out: Entity[] = [];
  for (let id = r.minEntityId; id < r.nextEntityId; id++) {
    const e = world.find(`rc-${id}`);
    if (e !== null && world.alive(e)) out.push(e);
  }
  return out;
}

export const CHUNK_LENGTH = 20;
export const TOTAL_CHUNKS = 5;
export const FINISH_DISTANCE = CHUNK_LENGTH * TOTAL_CHUNKS; // 100m across 5 escalating chunks
export const LANE_WIDTH = 2.4;
export const LOOKAHEAD_DISTANCE = 54;
export const RECYCLE_BEHIND = 16;

export const Hazard = defineComponent("RunnerHazard", {
  kind: u32(), // 1 = hurdle, 2 = beam, 3 = barrier
  nearMissed: u32(),
});

export const ChunkMember = defineComponent("RunnerChunkMember", {
  chunkIndex: u32(),
  endDist: f32(),
});

export const TrackDeck = defineComponent("RunnerTrackDeck", {
  startX: f32(),
  endX: f32(),
});

export const CoinTag = defineComponent("RunnerCoin", {});

interface PrefabBank {
  readonly track: PrefabAsset;
  readonly hurdle: PrefabAsset;
  readonly beam: PrefabAsset;
  readonly barrier: PrefabAsset | null;
  readonly coin: PrefabAsset;
  readonly energy: PrefabAsset;
  readonly shield: PrefabAsset;
  readonly magnet: PrefabAsset;
  readonly finish: PrefabAsset;
}

export interface ChunkRunState {
  nextChunk: number;
  lastPattern: number;
  chunksSpawned: number;
  chunksRecycled: number;
  finishSpawned: number;
  minEntityId: number;
  nextEntityId: number;
}

function loadPrefabs(world: World, is2d: boolean): PrefabBank {
  // Literal paths so static publish bundling retains every chunk prefab.
  return {
    track: must(og.load.prefab(world, "base/kit/track")),
    hurdle: must(og.load.prefab(world, "base/kit/hurdle")),
    beam: must(og.load.prefab(world, "base/kit/beam")),
    barrier: is2d ? null : must(og.load.prefab(world, "base/kit/barrier")),
    coin: must(og.load.prefab(world, "base/kit/coin")),
    energy: must(og.load.prefab(world, "base/kit/energy")),
    shield: must(og.load.prefab(world, "base/kit/shield")),
    magnet: must(og.load.prefab(world, "base/kit/magnet")),
    finish: must(og.load.prefab(world, "base/kit/finish")),
  };
}

export function preloadChunkPrefabs(world: World, is2d: boolean): void {
  loadPrefabs(world, is2d);
}

function spawnMember(
  world: World,
  r: ChunkRunState,
  prefab: PrefabAsset,
  pos: Vector3,
  chunkIndex: number,
  endDist: number,
): Entity {
  const name = `rc-${r.nextEntityId++}`;
  const e = must(world.instantiate(prefab, { name, position: pos }));
  must(world.insert(e, ChunkMember, { chunkIndex, endDist }));
  return e;
}

function laneX(lane: number): number {
  return (lane - 1) * LANE_WIDTH;
}

function spawnHazard3d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  kind: 1 | 2 | 3,
  lane: number,
  dist: number,
  chunkIndex: number,
  endDist: number,
) {
  const prefab = kind === 1 ? bank.hurdle : kind === 2 ? bank.beam : bank.barrier!;
  const y = kind === 1 ? 0.34 : kind === 2 ? 0 : 0.825;
  const x = kind === 2 ? 0 : laneX(lane);
  const e = spawnMember(world, r, prefab, { x, y, z: -dist }, chunkIndex, endDist);
  must(world.insert(e, Hazard, { kind, nearMissed: 0 }));
}

function spawnCoin3d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  lane: number,
  y: number,
  dist: number,
  chunkIndex: number,
  endDist: number,
) {
  const e = spawnMember(world, r, bank.coin, { x: laneX(lane), y, z: -dist }, chunkIndex, endDist);
  must(world.insert(e, CoinTag, {}));
}

function spawnPickup3d(
  world: World,
  r: ChunkRunState,
  prefab: PrefabAsset,
  lane: number,
  y: number,
  dist: number,
  chunkIndex: number,
  endDist: number,
) {
  spawnMember(world, r, prefab, { x: laneX(lane), y, z: -dist }, chunkIndex, endDist);
}

function spawnChunk3d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  chunkIndex: number,
  pattern: number,
) {
  const start = chunkIndex * CHUNK_LENGTH;
  const end = start + CHUNK_LENGTH;
  // Modular 20m track deck segment.
  spawnMember(world, r, bank.track, { x: 0, y: 0, z: -start }, chunkIndex, end);

  if (chunkIndex === 0) {
    // Opening chunk (0..20m): inviting coin line, first center hurdle + arc coin, shield pickup.
    spawnCoin3d(world, r, bank, 1, 0.65, start + 5, chunkIndex, end);
    spawnCoin3d(world, r, bank, 1, 0.65, start + 7, chunkIndex, end);
    spawnCoin3d(world, r, bank, 1, 0.65, start + 9, chunkIndex, end);
    spawnHazard3d(world, r, bank, 1, 1, start + 13.5, chunkIndex, end);
    spawnCoin3d(world, r, bank, 1, 1.65, start + 13.5, chunkIndex, end);
    spawnCoin3d(world, r, bank, 0, 0.65, start + 13.5, chunkIndex, end);
    spawnPickup3d(world, r, bank.shield, 1, 0.72, start + 18.5, chunkIndex, end);
    return;
  }

  if (chunkIndex === 1) {
    // Guided feature chunk (20..40m): barriers, energy, coin magnet, overhead slide gate + 3-lane coin sweep.
    spawnHazard3d(world, r, bank, 3, 1, start + 4.5, chunkIndex, end);
    spawnHazard3d(world, r, bank, 3, 2, start + 4.5, chunkIndex, end);
    spawnCoin3d(world, r, bank, 0, 0.65, start + 3.0, chunkIndex, end);
    spawnCoin3d(world, r, bank, 0, 0.65, start + 4.8, chunkIndex, end);
    spawnPickup3d(world, r, bank.energy, 0, 0.72, start + 6.8, chunkIndex, end);

    spawnPickup3d(world, r, bank.magnet, 1, 0.72, start + 10.0, chunkIndex, end);
    spawnPickup3d(world, r, bank.magnet, 0, 0.72, start + 10.0, chunkIndex, end);

    spawnHazard3d(world, r, bank, 2, 1, start + 15.0, chunkIndex, end);
    spawnCoin3d(world, r, bank, 0, 0.42, start + 15.0, chunkIndex, end);
    spawnCoin3d(world, r, bank, 1, 0.42, start + 15.0, chunkIndex, end);
    spawnCoin3d(world, r, bank, 2, 0.42, start + 15.0, chunkIndex, end);
    return;
  }

  // Procedural escalating patterns (chunks 2..5): every pattern puts at least one center-lane hazard
  // so unsteered runs stay challenging while skilled lane/jump/slide play flows cleanly.
  switch (pattern) {
    case 0: {
      // Slalom Barriers: left & center blocked -> right lane ribbon, then side barriers -> center alley.
      spawnHazard3d(world, r, bank, 3, 0, start + 4.5, chunkIndex, end);
      spawnHazard3d(world, r, bank, 3, 1, start + 4.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.65, start + 3.2, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.65, start + 5.2, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.65, start + 7.2, chunkIndex, end);

      spawnHazard3d(world, r, bank, 3, 0, start + 13.5, chunkIndex, end);
      spawnHazard3d(world, r, bank, 3, 2, start + 13.5, chunkIndex, end);
      spawnPickup3d(world, r, bank.energy, 1, 0.72, start + 13.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 1, 0.65, start + 16.5, chunkIndex, end);
      break;
    }
    case 1: {
      // Hurdle Wave + Jump Arcs + Magnet/Shield bonus.
      spawnHazard3d(world, r, bank, 1, 0, start + 5.0, chunkIndex, end);
      spawnHazard3d(world, r, bank, 1, 1, start + 5.0, chunkIndex, end);
      spawnHazard3d(world, r, bank, 1, 2, start + 5.0, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 1.65, start + 5.0, chunkIndex, end);
      spawnCoin3d(world, r, bank, 1, 1.65, start + 5.0, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 1.65, start + 5.0, chunkIndex, end);

      spawnPickup3d(world, r, chunkIndex % 2 === 0 ? bank.magnet : bank.shield, 1, 0.72, start + 10.5, chunkIndex, end);

      spawnHazard3d(world, r, bank, 1, 1, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 0.65, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 1, 1.65, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.65, start + 15.5, chunkIndex, end);
      break;
    }
    case 2: {
      // Overhead Slide Gate into Split Alley.
      spawnHazard3d(world, r, bank, 2, 1, start + 5.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 0.42, start + 5.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 1, 0.42, start + 5.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.42, start + 5.5, chunkIndex, end);

      spawnHazard3d(world, r, bank, 3, 1, start + 14.0, chunkIndex, end);
      spawnHazard3d(world, r, bank, 3, 2, start + 14.0, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 0.65, start + 12.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 0.65, start + 14.5, chunkIndex, end);
      spawnPickup3d(world, r, bank.energy, 0, 0.72, start + 16.5, chunkIndex, end);
      break;
    }
    case 3: {
      // Double-Gate Gauntlet: center barrier flanked by jumpable hurdles, then overhead beam.
      spawnHazard3d(world, r, bank, 1, 0, start + 5.0, chunkIndex, end);
      spawnHazard3d(world, r, bank, 3, 1, start + 5.0, chunkIndex, end);
      spawnHazard3d(world, r, bank, 1, 2, start + 5.0, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 1.65, start + 5.0, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 1.65, start + 5.0, chunkIndex, end);

      spawnPickup3d(world, r, bank.magnet, 1, 0.72, start + 10.0, chunkIndex, end);
      spawnHazard3d(world, r, bank, 2, 1, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 0.42, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 1, 0.42, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.42, start + 15.5, chunkIndex, end);
      break;
    }
    default: {
      // Speed Alley: alternating barriers + bonus shield + final jump hurdle.
      spawnHazard3d(world, r, bank, 3, 1, start + 4.5, chunkIndex, end);
      spawnHazard3d(world, r, bank, 3, 0, start + 4.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.65, start + 4.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 2, 0.65, start + 6.5, chunkIndex, end);

      spawnPickup3d(world, r, bank.shield, 1, 0.72, start + 10.5, chunkIndex, end);
      spawnHazard3d(world, r, bank, 1, 1, start + 15.5, chunkIndex, end);
      spawnHazard3d(world, r, bank, 3, 2, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 1, 1.65, start + 15.5, chunkIndex, end);
      spawnCoin3d(world, r, bank, 0, 0.65, start + 15.5, chunkIndex, end);
      break;
    }
  }
}

function spawnDeck2d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  centerX: number,
  zOffset: number,
  chunkIndex: number,
  endDist: number,
) {
  const e = spawnMember(world, r, bank.track, { x: centerX, y: -0.35, z: zOffset }, chunkIndex, endDist);
  must(world.insert(e, TrackDeck, { startX: centerX - 6, endX: centerX + 6 }));
}

function spawnHazard2d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  kind: 1 | 2,
  x: number,
  chunkIndex: number,
  endDist: number,
) {
  const prefab = kind === 1 ? bank.hurdle : bank.beam;
  const y = kind === 1 ? 0.34 : 1.32;
  const e = spawnMember(world, r, prefab, { x, y, z: 0 }, chunkIndex, endDist);
  must(world.insert(e, Hazard, { kind, nearMissed: 0 }));
}

function spawnCoin2d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  x: number,
  y: number,
  chunkIndex: number,
  endDist: number,
) {
  const e = spawnMember(world, r, bank.coin, { x, y, z: 0 }, chunkIndex, endDist);
  must(world.insert(e, CoinTag, {}));
}

function spawnSolidDecks2d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  start: number,
  chunkIndex: number,
  end: number,
) {
  const zBase = (chunkIndex % 2) * -0.004;
  spawnDeck2d(world, r, bank, start + 6.0, zBase, chunkIndex, end);
  spawnDeck2d(world, r, bank, start + 14.0, zBase - 0.002, chunkIndex, end);
}

function spawnPitDecks2d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  start: number,
  chunkIndex: number,
  end: number,
) {
  // Leaves a clean 3.2m jumpable gap at [start + 6.0, start + 9.2].
  const zBase = (chunkIndex % 2) * -0.004;
  spawnDeck2d(world, r, bank, start + 0.0, zBase, chunkIndex, end);
  spawnDeck2d(world, r, bank, start + 15.2, zBase - 0.002, chunkIndex, end);
}

function spawnChunk2d(
  world: World,
  r: ChunkRunState,
  bank: PrefabBank,
  chunkIndex: number,
  pattern: number,
) {
  const start = chunkIndex * CHUNK_LENGTH;
  const end = start + CHUNK_LENGTH;

  if (chunkIndex === 0) {
    // Opening chunk (0..20m): solid floor, coins, first low hurdle + arc coin, shield.
    spawnSolidDecks2d(world, r, bank, start, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 5, 0.65, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 7, 0.65, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 9, 0.65, chunkIndex, end);
    spawnHazard2d(world, r, bank, 1, start + 13.5, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 13.5, 1.95, chunkIndex, end);
    spawnMember(world, r, bank.shield, { x: start + 18.5, y: 0.68, z: 0 }, chunkIndex, end);
    return;
  }

  if (chunkIndex === 1) {
    // Guided feature chunk (20..40m): magnet pickup, jumpable pit gap (26..29.2), energy, slide beam + sky coins.
    spawnPitDecks2d(world, r, bank, start, chunkIndex, end);
    spawnMember(world, r, bank.magnet, { x: start + 2.8, y: 0.72, z: 0 }, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 7.6, 1.95, chunkIndex, end);
    spawnMember(world, r, bank.energy, { x: start + 11.2, y: 0.72, z: 0 }, chunkIndex, end);
    spawnHazard2d(world, r, bank, 2, start + 15.5, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 15.5, 0.42, chunkIndex, end);
    spawnCoin2d(world, r, bank, start + 16.8, 2.15, chunkIndex, end);
    return;
  }

  // Procedural escalating 2D patterns (chunks 2..5).
  switch (pattern) {
    case 0: {
      // Double-Jump Hurdles + High Coin Arc.
      spawnSolidDecks2d(world, r, bank, start, chunkIndex, end);
      spawnHazard2d(world, r, bank, 1, start + 4.8, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 4.8, 2.65, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 6.6, 2.15, chunkIndex, end);
      spawnMember(world, r, bank.energy, { x: start + 10.5, y: 0.72, z: 0 }, chunkIndex, end);
      spawnHazard2d(world, r, bank, 1, start + 15.0, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 15.0, 1.95, chunkIndex, end);
      break;
    }
    case 1: {
      // Pit Gap + Slide Beam Combo.
      spawnPitDecks2d(world, r, bank, start, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 7.6, 2.0, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 9.2, 1.4, chunkIndex, end);
      spawnHazard2d(world, r, bank, 2, start + 14.5, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 14.5, 0.42, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 16.2, 0.42, chunkIndex, end);
      break;
    }
    case 2: {
      // Magnet Sky-Line: magnet pulls down overhead coin stream across hurdle.
      spawnSolidDecks2d(world, r, bank, start, chunkIndex, end);
      spawnMember(world, r, bank.magnet, { x: start + 2.5, y: 0.72, z: 0 }, chunkIndex, end);
      spawnHazard2d(world, r, bank, 1, start + 6.5, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 6.5, 2.35, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 9.0, 2.45, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 11.5, 2.45, chunkIndex, end);
      spawnHazard2d(world, r, bank, 2, start + 15.5, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 15.5, 0.42, chunkIndex, end);
      break;
    }
    case 3: {
      // Pit + Shield + Hurdle Sprint.
      spawnPitDecks2d(world, r, bank, start, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 7.6, 1.95, chunkIndex, end);
      spawnMember(world, r, bank.shield, { x: start + 11.4, y: 0.72, z: 0 }, chunkIndex, end);
      spawnHazard2d(world, r, bank, 1, start + 16.0, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 16.0, 2.1, chunkIndex, end);
      break;
    }
    default: {
      // Slide & Hop (tests slide-to-jump air cancel!).
      spawnSolidDecks2d(world, r, bank, start, chunkIndex, end);
      spawnHazard2d(world, r, bank, 2, start + 5.2, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 5.2, 0.42, chunkIndex, end);
      spawnHazard2d(world, r, bank, 1, start + 12.6, chunkIndex, end);
      spawnCoin2d(world, r, bank, start + 12.6, 1.95, chunkIndex, end);
      spawnMember(world, r, bank.energy, { x: start + 16.8, y: 0.72, z: 0 }, chunkIndex, end);
      break;
    }
  }
}

function spawnFinishChunk(world: World, r: ChunkRunState, bank: PrefabBank, is2d: boolean) {
  const start = FINISH_DISTANCE;
  const end = start + CHUNK_LENGTH + 20;
  if (is2d) {
    spawnDeck2d(world, r, bank, start + 6.0, 0, TOTAL_CHUNKS, end);
    spawnDeck2d(world, r, bank, start + 18.0, -0.002, TOTAL_CHUNKS, end);
    spawnMember(world, r, bank.finish, { x: start, y: 1.7, z: 0 }, TOTAL_CHUNKS, end);
    spawnCoin2d(world, r, bank, start - 2.0, 0.75, TOTAL_CHUNKS, end);
  } else {
    spawnMember(world, r, bank.track, { x: 0, y: 0, z: -start }, TOTAL_CHUNKS, end);
    spawnMember(world, r, bank.finish, { x: 0, y: 0, z: -start }, TOTAL_CHUNKS, end);
    spawnCoin3d(world, r, bank, 1, 0.75, start - 2.0, TOTAL_CHUNKS, end);
  }
}

/**
 * Deterministically stream modular course chunks ahead of `distance` using `og.rng`,
 * and recycle/despawn passed chunk entities behind `distance - RECYCLE_BEHIND`.
 */
export function maintainCourseChunks(
  world: World,
  is2d: boolean,
  distance: number,
  r: ChunkRunState,
): void {
  const bank = loadPrefabs(world, is2d);

  // Spawn chunks ahead up to the lookahead horizon.
  while (r.nextChunk < TOTAL_CHUNKS && r.nextChunk * CHUNK_LENGTH <= distance + LOOKAHEAD_DISTANCE) {
    const idx = r.nextChunk;
    let pattern = 0;
    if (idx >= 2) {
      // Escalate available pattern pool by tier: chunks 2..3 use patterns 0..3, chunks 4+ unlock all 5.
      const maxPattern = idx >= 4 ? 4 : 3;
      const rng = must(world.resource(og.Rng));
      pattern = rng.integer(0, maxPattern);
      if (pattern === r.lastPattern) {
        pattern = (pattern + 1) % (maxPattern + 1);
      }
      r.lastPattern = pattern;
    }
    if (is2d) {
      spawnChunk2d(world, r, bank, idx, pattern);
    } else {
      spawnChunk3d(world, r, bank, idx, pattern);
    }
    r.nextChunk++;
    r.chunksSpawned++;
    if (idx >= 2) og.assert.reachable("runner chunk streamed");
  }

  // Spawn finish gate & runoff deck once approaching the milestone.
  if (!r.finishSpawned && distance + LOOKAHEAD_DISTANCE >= FINISH_DISTANCE) {
    spawnFinishChunk(world, r, bank, is2d);
    r.finishSpawned = 1;
  }

  // Recycle entities from passed chunks behind the runner.
  const cutoff = distance - RECYCLE_BEHIND;
  if (cutoff > 0) {
    let maxRecycledChunk = -1;
    let recycledCount = 0;
    let nextMin = r.nextEntityId;
    for (let id = r.minEntityId; id < r.nextEntityId; id++) {
      const e = world.find(`rc-${id}`);
      if (e === null || !world.alive(e)) continue;
      const m = world.get(e, ChunkMember);
      if (m.ok && m.value.endDist < cutoff) {
        must(world.despawn(e));
        recycledCount++;
        if (m.value.chunkIndex > maxRecycledChunk) maxRecycledChunk = m.value.chunkIndex;
      } else if (id < nextMin) {
        nextMin = id;
      }
    }
    r.minEntityId = nextMin;
    if (recycledCount > 0 && maxRecycledChunk + 1 > r.chunksRecycled) {
      r.chunksRecycled = maxRecycledChunk + 1;
      og.assert.reachable("runner chunk recycled");
    }
  }
}

/** Find a safe upcoming 2D track deck X position after a pit fall (zero hardcoded coords). */
export function find2dRecoveryX(
  world: World,
  r: { readonly minEntityId: number; readonly nextEntityId: number },
  fallX: number,
): number {
  let bestStart = Number.POSITIVE_INFINITY;
  let found = false;
  for (const e of liveChunkMembers(world, r)) {
    const d = world.get(e, TrackDeck);
    if (!d.ok) continue;
    if (d.value.endX > fallX + 1.5 && d.value.startX < bestStart) {
      bestStart = d.value.startX;
      found = true;
    }
  }
  if (found) {
    return Math.max(fallX + 1.4, bestStart + 1.4);
  }
  return fallX + 3.2;
}
