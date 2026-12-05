// The film's delivery: everything the film plays (its flow, segments, the
// dais, Mira, the music, sounds and every VFX pack) is the `stage` delivery
// pack (project.ts `packs`), not the boot. The boot holds the engine, the
// title and the shell; the stage bundle opens at start and downloads behind
// the title, and the flow starts once it is ready, so the shell's loading
// screen waits on it before play.
import { Asset, defineResource, Entity, og, str, u32, type World } from "@origingame/engine";

/** The stage pack's cooked directory (og-cook writes non-base packs under delivery/). */
const STAGE_BUNDLE = "cooked/delivery/stage";

export const Film = defineResource("Film", {
  /** The stage bundle (0 before it is opened). */
  bundle: Asset(),
  /** The film's flow (0 until the stage bundle is ready and it starts). */
  flow: Entity(),
  /** The node to start at when the flow starts (empty: the dialogue's start). */
  node: str(16),
  /** 1 once play asked for the film before the stage bundle was ready; 2 once its start is scheduled (filmWaiting). */
  wanted: u32(),
});

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The film's flow, or null before the stage bundle is ready. */
export function filmFlow(world: World): Entity | null {
  const film = world.resource(Film);
  return film.ok && film.value.flow !== 0 && world.alive(film.value.flow) ? film.value.flow : null;
}

/** How much of the stage bundle has arrived, 0 to 1 (presentation only). */
export function filmProgress(world: World): number {
  const film = world.resource(Film);
  if (!film.ok || film.value.bundle === 0) return 0;
  const progress = og.load.progress(world, film.value.bundle);
  return progress.ok ? progress.value.fraction : 0;
}

/** Open the stage bundle so it downloads behind the title. */
export function openStage(world: World): void {
  const film = must(world.resource(Film));
  if (film.bundle === 0) film.bundle = must(og.load.bundle(world, STAGE_BUNDLE));
}

/**
 * From a system: once the stage bundle a waiting film asked for is ready,
 * schedule its start (the `sfx_begin` command, which runs between ticks,
 * where og.flow.start may) for the next tick boundary.
 */
export function filmWaiting(world: World): void {
  const film = must(world.resource(Film));
  if (film.wanted !== 1 || filmProgress(world) < 1) return;
  must(og.commands.schedule(world, "0:sfx_begin"));
  film.wanted = 2;
}

/**
 * Open the stage bundle, and once it is ready load the film's dialogues and
 * start its flow (at `Film.node`), playing when the shell is: outside a
 * system only (setup, a command or a UI callback: New Game, or the loading
 * screen's Continue when the bundle lands after setup), as og.story.load's
 * first load and og.flow.start are. Natively the bundle is ready at once.
 */
export function beginFilm(world: World): void {
  openStage(world);
  const film = must(world.resource(Film));
  if (filmFlow(world) !== null) return;
  if (filmProgress(world) < 1) {
    // A web build's bundle lands at a later tick boundary: filmWaiting
    // schedules this again then.
    film.wanted = 1;
    return;
  }
  film.wanted = 0;
  // The flow names its choices by key as it starts: their tables first (the
  // UI's imports register them only once it mounts).
  for (const table of ["base/strings/story.en", "base/strings/story.zh"]) must(og.i18n.load(world, table));
  must(og.story.load(world, "base/story/vigil"));
  must(og.story.load(world, "base/story/rekindle"));
  must(og.story.load(world, "base/story/archive"));
  must(og.flow.load(world, "archive"));
  film.flow = must(og.flow.start(world, { dialogue: "archive", node: film.node, paused: world.state("session") !== "playing" }));
}
