import { defineResource, defineSystem, og, u32, type World } from "@origingame/engine";
import { StudyRequest } from "./state.ts";
import { Testimony } from "./testimony.ts";

const RELIQUARY = "base/timelines/reliquary";

/** The reliquary cutscene's progress: started, its marker passed, ended (or skipped), and held by a menu. */
export const Cutscene = defineResource("Cutscene", {
  held: u32(0),
  started: u32(0),
  opened: u32(0),
  ended: u32(0),
  skipped: u32(0),
});

/** Loads the reliquary cutscene onto its own entity, stopped until the verdict is heard. */
export function startCutscene(world: World): void {
  const asset = og.load.timeline(world, RELIQUARY);
  if (!asset.ok) throw new Error(asset.reason);
  const e = world.spawn({ name: "reliquary-cutscene" });
  if (!e.ok) throw new Error(e.reason);
  world.insert(e.value, og.Timeline, { asset: asset.value, playing: false });
}

/** Holds the cutscene where it is while a menu covers the study. */
export function setCutscenePaused(world: World, paused: boolean): void {
  const e = world.find("reliquary-cutscene");
  const c = world.resource(Cutscene);
  if (e === null || !c.ok) return;
  if (paused && c.value.held === 0 && c.value.started > c.value.ended) {
    og.timeline.pause(world, e);
    c.value.held = 1;
  } else if (!paused && c.value.held !== 0) {
    og.timeline.play(world, e);
    c.value.held = 0;
  }
}

/** Plays the reliquary opening once Solen's testimony has been heard; skip stops it. */
export const ReliquaryCutscene = defineSystem(
  "ReliquaryCutscene",
  {
    reads: [og.DialogueEnded, og.TimelineStarted, og.TimelineMarker, og.TimelineEnded, StudyRequest],
    access: { resources: [Testimony], resourcesWrite: [Cutscene] },
  },
  (_q, _time, world) => {
    const c = world.resource(Cutscene);
    const t = world.resource(Testimony);
    const e = world.find("reliquary-cutscene");
    if (!c.ok || !t.ok || e === null) return;
    for (const ev of world.events(og.DialogueEnded)) {
      if (ev.conversation === t.value.testimony && c.value.started === c.value.ended) og.timeline.play(world, e);
    }
    for (const ev of world.events(og.TimelineStarted)) {
      if (ev.entity !== e) continue;
      c.value.started += 1;
      og.assert.reachable("the reliquary cutscene starts", {});
    }
    for (const ev of world.events(og.TimelineMarker)) {
      if (ev.entity === e && ev.name === "reliquary.open") {
        c.value.opened += 1;
        og.assert.reachable("the reliquary opens", { time: ev.time });
      }
    }
    for (const ev of world.events(og.TimelineEnded)) {
      if (ev.entity === e) c.value.ended = c.value.started;
    }
    const playing = c.value.started > c.value.ended;
    const skip = og.input.isActionJustPressed(world, "skip") || world.events(StudyRequest).some((r) => r.action === "skip");
    if (playing && skip) {
      og.timeline.stop(world, e);
      c.value.ended = c.value.started;
      c.value.skipped += 1;
      og.assert.reachable("the cutscene is skipped", {});
    }
  },
);

/** Cutscene facts for tests. */
export function cutsceneFacts(world: World) {
  const c = world.resource(Cutscene);
  const e = world.find("reliquary-cutscene");
  const tl = e === null ? null : world.get(e, og.Timeline);
  const info = tl && tl.ok ? og.timeline.info(world, tl.value.asset) : null;
  // Where the middle of the reliquary (0.36 m tall) lands on the play surface, in CSS pixels.
  const camera = world.resource(og.Camera);
  const reliquary = world.find("vault-reliquary");
  const at = reliquary === null ? null : world.get(reliquary, og.Transform);
  const seen = camera.ok && at && at.ok ? camera.value.worldToScreen({ x: at.value.position.x, y: at.value.position.y + 0.18, z: at.value.position.z }) : null;
  return {
    reliquaryX: seen ? Math.round(seen.x) : -1,
    reliquaryY: seen ? Math.round(seen.y) : -1,
    cutsceneStarted: c.ok ? c.value.started : 0,
    cutsceneOpened: c.ok ? c.value.opened : 0,
    cutsceneEnded: c.ok ? c.value.ended : 0,
    cutsceneSkipped: c.ok ? c.value.skipped : 0,
    cutscenePlaying: tl && tl.ok && tl.value.playing ? 1 : 0,
    cutsceneTime: tl && tl.ok ? Math.round(tl.value.time * 10) / 10 : 0,
    cutsceneDuration: info && info.ok ? info.value.duration : 0,
    cutsceneMarkers: info && info.ok ? info.value.markers.length : 0,
  };
}
