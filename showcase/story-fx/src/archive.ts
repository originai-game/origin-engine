// The film's game side: the vigil's conversation with Orin, which picks the
// rite the flow takes as the vigil's outcome, and the Archive of Spells, the
// gallery that opens every VFX volume on the dais once the Codex is lit.
import { defineEvent, defineResource, defineSystem, Entity, f32, og, str, u32, type Vector3, type World } from "@origingame/engine";
import { beginFilm, Film, filmFlow, filmWaiting } from "./film.ts";
import { syncHud } from "./hud.tsx";
import { VOLUMES, type Exhibit, type Volume } from "../lib/volumes.ts";

export function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

/** A request from the HUD or a command, handled by the Archive system. */
export const ArchiveAction = defineEvent("ArchiveAction", { action: str(32), value: str(64) });

export function sendArchive(world: World, action: string, value = "") {
  must(og.input.intent(world, ArchiveAction, { action, value }));
}

/** Seconds each exhibit holds the dais before the next page turns. */
export const EXHIBIT_S = 5;
/** Seconds a line of the vigil stays up when the conversation runs by itself. */
const AUTO_LINE_S = 2.6;
/** Where the 2D volumes' stage hangs, far above the dais and out of its shots. */
const STAGE: Vector3 = { x: 0, y: 80, z: 0 };
const STAGE_W = 16;
const STAGE_H = (STAGE_W * 705) / 1254;
/** Where a 3D exhibit plays: on the floor in front of the brazier. */
const DAIS_SPOT: Vector3 = { x: 1.25, y: 0.02, z: 0.85 };

export const Archive = defineResource("Archive", {
  /** The vigil's conversation (0 none). */
  conversation: u32(),
  /** A line advanced by itself after this many seconds shown (auto mode). */
  lineAge: f32(),
  auto: u32(),
  /** A rite asked for by a command: picked as soon as the choices show. */
  pendingRite: str(16),
  /** The node whose segment began last. */
  node: str(16),
  /** The gallery: volume and exhibit on the dais, seconds into it. */
  volume: u32(),
  exhibit: u32(),
  exhibitAge: f32(),
  /** Pages turn by themselves (else they are held open). */
  turning: u32(1),
  /** Gallery has staged its first exhibit. */
  open: u32(),
  /** Spawned exhibit entity (0 none) and the 2D stage's backdrop. */
  effect: Entity(),
  stage: Entity(),
  /** Exhibits spawned and those refused, over the run. */
  spawned: u32(),
  refused: u32(),
  lastRefusal: str(160),
  /** Bit per volume that spawned at least one exhibit. */
  volumesShown: u32(),
  /** og.vfx.survey: exhibits that loaded and spawned, and the packs among them. */
  surveyed: u32(),
  surveyPacks: u32(),
  surveyFailed: u32(),
  surveyFirstFailure: str(160),
  orbit: f32(),
  /** Seconds until the held page is turned to again (`sfx_hold:8`; 0 none). */
  restage: f32(),
  /** The flow is held for the streaming group its node waits for (1). */
  loading: u32(),
  /** The rites' own effects' events seen: base/fx/strike's `impact`, base/fx/kindle's `kindled`. */
  impacts: u32(),
  kindled: u32(),
});

/** A runtime bundle names its groups under its pack (project.ts `packs`). */
const STAGE_GROUP = "stage/stage";
const SKY_GROUP = "stage/sky";
const GALLERY_GROUP = "stage/gallery";

/** The scene every live segment plays on; its group streams in after play starts. */
export const DAIS = "base/scenes/dais";
/** What streams behind play once the dais is in place: the full sky and the gallery. */
const AFTERGLOW = "base/scenes/afterglow";
function resident(world: World, group: string): boolean {
  const s = og.stream.status(world, group);
  return s.ok && s.value.state === "resident";
}

/** The group a node waits for before it plays: the gallery for the Archive, else the dais's stage. */
const groupFor = (node: string) => (node === "archive" ? GALLERY_GROUP : STAGE_GROUP);

/** How much of the group the film waits for has arrived, 0 to 1: presentation only, never a tick's decision. */
export function stageProgress(world: World): number {
  const flow = filmFlow(world);
  const node = flow === null ? "" : (og.flow.view(world, flow)?.node ?? "");
  const s = og.stream.status(world, groupFor(node));
  return s.ok ? s.value.progress : 0;
}

/** Light and draw the dais by the full sky (base/sky/archive-night) once it is in place (the dais's scene brings the start sky each time it is placed). */
function fullSky(world: World) {
  if (!resident(world, SKY_GROUP)) return;
  const env = world.resource(og.Environment);
  const sky = og.load.environment(world, "base/sky/archive-night");
  if (env.ok && sky.ok && env.value.map !== 0 && env.value.map !== sky.value) env.value.map = sky.value;
}

const exhibitPath = (v: Volume, e: Exhibit) => `base/vfx/${v.pack}/${e.id}`;
// Every og.load names its asset under a literal folder, so the publish build
// retains that folder alone: a computed path without one keeps every asset in
// the project, every font face included, in the boot.

const NONE = 0 as Entity;

function despawnIfAlive(world: World, e: Entity) {
  if (e !== NONE && world.alive(e)) must(world.despawn(e));
}

// The dais's light (content/scenes/dais.ts), and the gallery's: the house
// lights go down while a volume is open so each spell carries the light.
const DAIS_LIGHT = { intensity: 0.55, background: 1 };
const GALLERY_LIGHT = { intensity: 0.08, background: 0.3 };

function houseLights(world: World, to: { intensity: number; background: number }, k: number) {
  const env = world.resource(og.Environment);
  if (!env.ok) return;
  env.value.intensity += (to.intensity - env.value.intensity) * k;
  env.value.backgroundIntensity += (to.background - env.value.backgroundIntensity) * k;
}

function clearGallery(world: World, a: ReturnType<typeof archiveOf>) {
  houseLights(world, DAIS_LIGHT, 1);
  despawnIfAlive(world, a.effect);
  despawnIfAlive(world, a.stage);
  a.effect = NONE;
  a.stage = NONE;
  a.open = 0;
}

export function archiveOf(world: World) {
  return must(world.resource(Archive));
}

/** The film's flow, which every rite and the gallery's close advance. */
const flowOf = filmFlow;

function stageBackdrop(world: World, v: Volume): Entity {
  const tex = must(v.pack === "cartoon" ? og.load.texture(world, "base/stages/cartoon") : og.load.texture(world, "base/stages/pixel"));
  const e = must(world.spawn({ position: STAGE }));
  must(world.insert(e, og.Sprite, { texture: tex, width: STAGE_W, height: STAGE_H, layer: 0, toneMapped: false }));
  return e;
}

/** A 3D pack's effect, played through og.Vfx. */
function spawnVfx(world: World, v: Volume, ex: Exhibit, position: Vector3, scale: number, seed: number) {
  const asset = og.load.vfx(world, `base/vfx/${v.pack}/${ex.id}`);
  if (!asset.ok) return asset;
  const info = og.vfx.info(world, asset.value);
  if (!info.ok) return info;
  if (info.value.elements.length === 0) return { ok: false as const, reason: "no elements" };
  // Kept when it ends (despawn off): a one-shot plays again in place (replayEnded).
  const e = world.spawn({ position });
  if (!e.ok) return e;
  must(world.insert(e.value, og.Vfx, { asset: asset.value, scale, seed, startTick: world.tick, despawn: false }));
  return e;
}

/**
 * A 2D pack's effect: its vfx2d recipe cooks to a flipbook sheet, played as a
 * sprite in the 2D order over the stage's backdrop, standing on its foot.
 */
function spawnFlipbook(world: World, v: Volume, ex: Exhibit, position: Vector3, scale: number) {
  const sheet = og.load.flipbook(world, `base/vfx/${v.pack}/${ex.id}`);
  if (!sheet.ok) return sheet;
  const f = sheet.value;
  if (f.frames === 0) return { ok: false as const, reason: "no frames" };
  const height = STAGE_H * 0.7 * scale;
  const width = (height * f.frameWidth) / Math.max(1, f.frameHeight);
  const e = world.spawn({ position });
  if (!e.ok) return e;
  // The flipbook supplies the sprite its frame and pivot; drawn as given,
  // like the stage behind it (both outside the tone curve, so in one pass).
  must(world.insert(e.value, og.Sprite, { width, height, layer: 1, toneMapped: false }));
  must(world.insert(e.value, og.Flipbook, { sheet: f.sheet, clip: 0 }));
  return e;
}

/** Put the exhibit on the dais (or the 2D stage): the effect, and its backdrop for a layered volume. */
function stageExhibit(world: World, a: ReturnType<typeof archiveOf>) {
  const v = VOLUMES[a.volume]!;
  const ex = v.exhibits[a.exhibit]!;
  despawnIfAlive(world, a.effect);
  a.effect = NONE;
  if (v.layered && a.stage === NONE) a.stage = stageBackdrop(world, v);
  if (!v.layered && a.stage !== NONE) {
    despawnIfAlive(world, a.stage);
    a.stage = NONE;
  }
  const spawned = v.layered
    ? spawnFlipbook(world, v, ex, { x: STAGE.x, y: STAGE.y - STAGE_H * 0.08 + ex.lift, z: 0.1 }, ex.scale)
    : spawnVfx(world, v, ex, { x: DAIS_SPOT.x, y: DAIS_SPOT.y + ex.lift, z: DAIS_SPOT.z }, ex.scale, 1 + a.volume * 8 + a.exhibit);
  if (spawned.ok) {
    a.effect = spawned.value;
    a.spawned += 1;
    a.volumesShown |= 1 << a.volume;
  } else {
    a.refused += 1;
    a.lastRefusal = `${exhibitPath(v, ex)}: ${spawned.reason}`.slice(0, 160);
  }
  a.exhibitAge = 0;
  a.open = 1;
  playCue(world, "summon", 0.45);
}

/** A one-shot exhibit that ends before its page turns plays again in place (it is kept: og.Vfx.despawn is off). */
function replayEnded(world: World, a: ReturnType<typeof archiveOf>) {
  if (a.effect === NONE) return;
  const vfx = world.get(a.effect, og.Vfx);
  if (!vfx.ok) return;
  const info = og.vfx.info(world, vfx.value.asset);
  if (info.ok && !info.value.loop && vfx.value.ran !== 0xffffffff && vfx.value.elapsed >= info.value.duration) {
    must(world.set(a.effect, og.Vfx, { startTick: world.tick }));
  }
}

/** A cue of base/sfx/ by its name. */
function playCue(world: World, cue: string, volume: number) {
  const sound = og.load.sound(world, `base/sfx/${cue}`);
  if (sound.ok) og.audio.playFeedback(world, sound.value, { volume });
}

/** Frame the exhibit: a slow orbit round the dais, or the 2D stage square on. */
function frameGallery(world: World, a: ReturnType<typeof archiveOf>, dt: number) {
  houseLights(world, GALLERY_LIGHT, Math.min(1, dt * 2.5));
  const cam = world.resource(og.Camera);
  if (!cam.ok) return;
  const camera = cam.value;
  const v = VOLUMES[a.volume]!;
  const ex = v.exhibits[a.exhibit]!;
  if (v.layered) {
    camera.orthographic = true;
    camera.height = STAGE_H;
    camera.position = { x: STAGE.x, y: STAGE.y, z: 20 };
    camera.quaternion = { x: 0, y: 0, z: 0, w: 1 };
    return;
  }
  camera.orthographic = false;
  // Front three-quarter, a little above: the spell stands on the open floor
  // against the night, the brazier off to its left behind it.
  const d = ex.frame;
  const angle = 0.3 + Math.sin(a.orbit * 0.25) * 0.22;
  const target = { x: DAIS_SPOT.x, y: DAIS_SPOT.y + ex.lift + d * 0.15, z: DAIS_SPOT.z };
  camera.fov = 38;
  camera.position = { x: target.x + Math.sin(angle) * d, y: target.y + d * 0.2, z: target.z + Math.cos(angle) * d };
  camera.lookAt(target);
}

function choose(world: World, a: ReturnType<typeof archiveOf>, id: string): boolean {
  const view = og.story.view(world, a.conversation);
  const choice = view?.choices.find((c) => c.id === id);
  if (!view || !choice || !choice.enabled) return false;
  must(og.story.choose(world, a.conversation, choice.index));
  a.lineAge = 0;
  return true;
}

function advanceLine(world: World, a: ReturnType<typeof archiveOf>) {
  const view = og.story.view(world, a.conversation);
  if (view && !view.ended && view.choices.length === 0) must(og.story.advance(world, a.conversation));
  a.lineAge = 0;
  playCue(world, "page", 0.35);
}

function stopConversation(world: World, a: ReturnType<typeof archiveOf>) {
  if (a.conversation !== 0) og.story.stop(world, a.conversation);
  a.conversation = 0;
  a.pendingRite = "";
}

function turnVolume(world: World, a: ReturnType<typeof archiveOf>, volume: number, exhibit = 0) {
  const n = VOLUMES.length;
  const next = ((volume % n) + n) % n;
  if (VOLUMES[next]!.layered !== VOLUMES[a.volume]!.layered || next !== a.volume) {
    despawnIfAlive(world, a.stage);
    a.stage = NONE;
  }
  a.volume = next;
  a.exhibit = Math.min(exhibit, VOLUMES[next]!.exhibits.length - 1);
  a.orbit = 0;
  // Before the Archive opens the page is only marked: the gallery stages it
  // as it opens (its assets are the stage bundle's, which may still be on
  // its way).
  if (a.open === 1) stageExhibit(world, a);
}

/** Load and spawn every exhibit of every volume once, keeping the count (the packs' smoke test). */
function survey(world: World, a: ReturnType<typeof archiveOf>) {
  a.surveyed = 0;
  a.surveyPacks = 0;
  a.surveyFailed = 0;
  a.surveyFirstFailure = "";
  VOLUMES.forEach((v, vi) => {
    for (const ex of v.exhibits) {
      const spawned = v.layered
        ? spawnFlipbook(world, v, ex, { x: 0, y: -40, z: 0 }, 1)
        : spawnVfx(world, v, ex, { x: 0, y: -40, z: 0 }, 1, 1);
      if (spawned.ok) {
        a.surveyed += 1;
        a.surveyPacks |= 1 << vi;
        must(world.despawn(spawned.value));
      } else {
        a.surveyFailed += 1;
        if (a.surveyFirstFailure === "") a.surveyFirstFailure = `${exhibitPath(v, ex)}: ${spawned.reason}`.slice(0, 160);
      }
    }
  });
}

export const ArchiveSystem = defineSystem(
  "Archive",
  {
    reads: [ArchiveAction, og.FlowSegment, og.StoryEvent, og.DialogueEnded, og.WorldRestored, og.VfxEvent],
    writes: [Archive, Film, og.Camera, og.Environment, og.Transform, og.Vfx, og.Sprite, og.Flipbook],
  },
  (_q, time, world) => {
    filmWaiting(world);
    const a = archiveOf(world);
    const flow = flowOf(world);
    const view = flow === null ? null : og.flow.view(world, flow);
    const dt = time.scaledDt;


    // Ask for the dais's group as soon as play starts: the prologue's film
    // covers the stage's download. A live segment that starts before its
    // group is resident (the Archive's: the gallery) waits behind the
    // loading screen.
    if (view !== null && !view.ended) must(og.scene.preload(world, DAIS));
    // Then the full sky and the gallery, behind play.
    if (view !== null && resident(world, STAGE_GROUP)) must(og.scene.preload(world, AFTERGLOW));
    fullSky(world);
    if (view !== null && view.node !== "" && view.node !== "prologue" && !view.ended) {
      const ready = resident(world, groupFor(view.node));
      if (!ready && a.loading === 0 && !view.paused) {
        must(og.flow.pause(world, flow!));
        a.loading = 1;
      } else if (ready && a.loading === 1) {
        must(og.flow.play(world, flow!));
        a.loading = 0;
      }
    }

    for (const seg of world.events(og.FlowSegment)) {
      if (a.node === "vigil" && seg.node !== "vigil") stopConversation(world, a);
      if (a.node === "archive" && seg.node !== "archive") clearGallery(world, a);
      a.node = seg.node;
      if (seg.node.startsWith("rite_")) {
        const q = og.story.quest(world, "rekindle");
        if (q && q.status === "active") og.story.completeQuest(world, "rekindle");
      }
    }

    // The vigil: once the crane settles at its hold, Orin speaks.
    if (view?.node === "vigil" && view.held && a.conversation === 0) {
      a.conversation = must(og.story.start(world, { dialogue: "vigil" }));
      a.lineAge = 0;
    }
    if (a.conversation !== 0) {
      const line = og.story.view(world, a.conversation);
      if (line && !line.ended) {
        a.lineAge += dt;
        if (a.pendingRite !== "") {
          // A rite asked for by a command: run the lines to the choices, take
          // it (once, refused when it is not open), then run its lines out.
          if (line.choices.length === 0) advanceLine(world, a);
          else a.pendingRite = a.pendingRite !== "*" && choose(world, a, a.pendingRite) ? "*" : "";
        } else if (a.auto === 1 && line.choices.length === 0 && a.lineAge >= AUTO_LINE_S) advanceLine(world, a);
      }
    }
    // Each counted only from its own effect: the packs' effects name lines
    // `impact` too.
    for (const ev of world.events(og.VfxEvent)) {
      if (ev.name === "impact" && ev.asset === must(og.load.vfx(world, "base/fx/strike"))) {
        a.impacts += 1;
        og.assert.reachable("the strike lands");
      } else if (ev.name === "kindled" && ev.asset === must(og.load.vfx(world, "base/fx/kindle"))) {
        a.kindled += 1;
        og.assert.reachable("the Codex kindles");
      }
    }
    for (const ev of world.events(og.StoryEvent)) {
      if (ev.name === "rite" && flow !== null && view?.node === "vigil") {
        const rite = ev.arg.replace(/"/g, "");
        must(og.flow.advance(world, flow, rite));
        playCue(world, rite === "flame" ? "ignite" : rite === "storm" ? "thunder" : "frost", 0.6);
      }
    }

    for (const act of world.events(ArchiveAction)) {
      if (act.action === "next") advanceLine(world, a);
      else if (act.action === "reply" || act.action === "rite") {
        if (act.action === "reply") choose(world, a, act.value);
        else if (a.conversation !== 0) a.pendingRite = choose(world, a, act.value) ? "*" : act.value;
      } else if (act.action === "auto") a.auto = act.value === "0" ? 0 : 1;
      else if (act.action === "volume") turnVolume(world, a, Number(act.value) || 0);
      else if (act.action === "prev") turnVolume(world, a, a.volume - 1);
      else if (act.action === "next-volume") turnVolume(world, a, a.volume + 1);
      else if (act.action === "exhibit") turnVolume(world, a, a.volume, Number(act.value) || 0);
      else if (act.action === "replay") stageExhibit(world, a);
      else if (act.action === "turning") a.turning = a.turning === 1 ? 0 : 1;
      else if (act.action === "restage") a.restage = Number(act.value) || 0;
      else if (act.action === "survey") survey(world, a);
      else if (act.action === "leave" && flow !== null && view?.node === "archive") {
        clearGallery(world, a);
        must(og.flow.advance(world, flow, "leave"));
      }
    }

    // A page turned to again on simulation time: a screenshot past a web
    // build's download shows the same moment of its exhibit as natively.
    if (a.restage > 0) {
      a.restage -= dt;
      if (a.restage <= 0) {
        a.restage = 0;
        turnVolume(world, a, a.volume, a.exhibit);
      }
    }
    // The Archive of Spells: pages turn on the dais while the segment holds.
    // It opens once its exhibits are resident (until then the loading screen holds it).
    if (view?.node === "archive" && !view.ended && (a.open === 1 || resident(world, GALLERY_GROUP))) {
      if (a.open === 0) {
        // The Archive fades in on the dimmed dais.
        houseLights(world, GALLERY_LIGHT, 1);
        stageExhibit(world, a);
      } else replayEnded(world, a);
      a.exhibitAge += dt;
      a.orbit += dt;
      if (a.turning === 1 && a.exhibitAge >= EXHIBIT_S) {
        const v = VOLUMES[a.volume]!;
        if (a.exhibit + 1 < v.exhibits.length) turnVolume(world, a, a.volume, a.exhibit + 1);
        else turnVolume(world, a, a.volume + 1);
      }
      frameGallery(world, a, dt);
    }
    syncHud(world);
  },
);

export const archiveCommands = {
  /** Show the film playing at a node: `sfx_play:rite_flame`. */
  sfx_play(world: World, args: readonly string[]) {
    const node = args[0] ?? "prologue";
    const flow = flowOf(world);
    if (flow !== null) must(og.flow.jump(world, flow, { node }));
    else {
      // Before the stage bundle is ready: the film starts there once it is.
      must(world.resource(Film)).node = node;
      beginFilm(world);
    }
  },
  /** Let the vigil's lines move on by themselves (`sfx_auto:0` stops it). */
  /** Start the film a web build asked for before its stage bundle landed (scheduled by filmWaiting). */
  sfx_begin: (world: World) => beginFilm(world),
  sfx_auto: (world: World, args: readonly string[]) => sendArchive(world, "auto", args[0] ?? "1"),
  /** Pick a reply in the vigil (`ask`, `flame`, `storm`, `frost`), running the lines up to the choices first. */
  sfx_rite: (world: World, args: readonly string[]) => sendArchive(world, "rite", args[0] ?? ""),
  sfx_next: (world: World) => sendArchive(world, "next"),
  /** Open the gallery's volume n (0-based) at its first exhibit, or exhibit e: `sfx_volume:3:1`. */
  sfx_volume(world: World, args: readonly string[]) {
    sendArchive(world, "volume", args[0] ?? "0");
    if (args[1] !== undefined) sendArchive(world, "exhibit", args[1]);
  },
  /** Hold the page open; `sfx_hold:8` also turns to it again 8 s later. */
  sfx_hold(world: World, args: readonly string[]) {
    sendArchive(world, "turning");
    if (args[0] !== undefined) sendArchive(world, "restage", args[0]);
  },
  sfx_replay: (world: World) => sendArchive(world, "replay"),
  sfx_survey: (world: World) => sendArchive(world, "survey"),
  sfx_leave: (world: World) => sendArchive(world, "leave"),
  sfx_locale: (world: World, args: readonly string[]) => og.i18n.setLocale(world, args[0] ?? "en"),
};

export function archiveFacts(world: World) {
  const a = archiveOf(world);
  const flow = flowOf(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  const line = a.conversation !== 0 ? og.story.view(world, a.conversation) : null;
  const frost = line?.choices.find((c) => c.id === "frost");
  const quest = og.story.quest(world, "rekindle");
  const totalExhibits = VOLUMES.reduce((n, v) => n + v.exhibits.length, 0);
  const bits = (m: number) => VOLUMES.reduce((n, _, i) => n + ((m >>> i) & 1), 0);
  return {
    node: view?.node ?? "",
    held: view?.held ? 1 : 0,
    ended: view?.ended ? 1 : 0,
    ask_enabled: line?.choices.find((c) => c.id === "ask")?.enabled ? 1 : 0,
    segment_ms: Math.round((view?.time ?? 0) * 1000),
    talking: line && !line.ended ? 1 : 0,
    line: line?.key ?? "",
    speaker: line?.speaker.name ?? "",
    choices: line?.choices.length ?? 0,
    frost_enabled: frost?.enabled ? 1 : 0,
    rite: String(og.story.get(world, "rite") ?? ""),
    insight: og.story.get(world, "insight") === true ? 1 : 0,
    quest: quest?.status ?? "",
    quest_stage: quest?.stage ?? "",
    volume: a.volume,
    exhibit: a.exhibit,
    gallery_open: a.open,
    effect_live: a.effect !== NONE && world.alive(a.effect) && (world.get(a.effect, og.Vfx).ok || world.get(a.effect, og.Flipbook).ok) ? 1 : 0,
    impacts: a.impacts,
    kindled: a.kindled,
    spawned: a.spawned,
    refused: a.refused,
    last_refusal: a.lastRefusal,
    volumes_shown: bits(a.volumesShown),
    volumes: VOLUMES.length,
    exhibits: totalExhibits,
    surveyed: a.surveyed,
    survey_packs: bits(a.surveyPacks),
    survey_failed: a.surveyFailed,
    survey_failure: a.surveyFirstFailure,
    locale: og.i18n.locale(world).active,
    loading: a.loading,
  };
}
