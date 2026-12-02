import { defineSystem, math, og, type Vector3, type World } from "@origingame/engine";
import { kitForm } from "./kit-config.ts";
import { playFilmCue, warmFilmAudio } from "./film-audio.ts";
import { filmHudStore, renderFilmHud, type FilmToastTone } from "./kit-hud.tsx";
import { Shell, sendShell, shellCommands, shellStates, shellStores, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";

const AMBIENT_INTERVAL_S = 3.4;
const TOAST_DURATION_S = 2.4;
const ORB_BASE_Y = 1.32;

interface FilmRuntimeState {
  ambientCooldown: number;
  qtePromptedNode: string;
  lastPendingChoice: number;
  toastTitle: string;
  toastDetail: string;
  toastTone: FilmToastTone;
  toastTtl: number;
  qteGrade: string;
}

interface Vec3Tuple {
  readonly x: number;
  readonly y: number;
  readonly z: number;
}

interface CameraShot {
  readonly duration: number;
  readonly fromPos: Vec3Tuple;
  readonly toPos: Vec3Tuple;
  readonly fromTarget: Vec3Tuple;
  readonly toTarget: Vec3Tuple;
  readonly fromFov: number;
  readonly toFov: number;
  readonly fromHeight: number;
  readonly toHeight: number;
}

const SHOTS_2D: Readonly<Record<string, CameraShot>> = {
  gatehouse: {
    duration: 8.4,
    fromPos: { x: -0.35, y: 1.35, z: 8 },
    toPos: { x: 0.12, y: 1.32, z: 8 },
    fromTarget: { x: -0.35, y: 1.35, z: 0 },
    toTarget: { x: 0.12, y: 1.32, z: 0 },
    fromFov: 45,
    toFov: 45,
    fromHeight: 6.0,
    toHeight: 5.15,
  },
  courtyard: {
    duration: 8.8,
    fromPos: { x: 0, y: 1.36, z: 8 },
    toPos: { x: 0.36, y: 1.3, z: 8 },
    fromTarget: { x: 0, y: 1.36, z: 0 },
    toTarget: { x: 0.36, y: 1.3, z: 0 },
    fromFov: 45,
    toFov: 45,
    fromHeight: 5.8,
    toHeight: 4.9,
  },
  ending_vigil: {
    duration: 5.5,
    fromPos: { x: -0.18, y: 1.36, z: 8 },
    toPos: { x: 0.04, y: 1.34, z: 8 },
    fromTarget: { x: -0.18, y: 1.36, z: 0 },
    toTarget: { x: 0.04, y: 1.34, z: 0 },
    fromFov: 45,
    toFov: 45,
    fromHeight: 5.5,
    toHeight: 6.15,
  },
  ending_escape: {
    duration: 5.5,
    fromPos: { x: 0.25, y: 1.32, z: 8 },
    toPos: { x: -0.35, y: 1.4, z: 8 },
    fromTarget: { x: 0.25, y: 1.32, z: 0 },
    toTarget: { x: -0.35, y: 1.4, z: 0 },
    fromFov: 45,
    toFov: 45,
    fromHeight: 5.1,
    toHeight: 6.4,
  },
  ending_truth: {
    duration: 5.5,
    fromPos: { x: -0.2, y: 1.34, z: 8 },
    toPos: { x: 0.4, y: 1.32, z: 8 },
    fromTarget: { x: -0.2, y: 1.34, z: 0 },
    toTarget: { x: 0.4, y: 1.32, z: 0 },
    fromFov: 45,
    toFov: 45,
    fromHeight: 5.8,
    toHeight: 4.55,
  },
};

const SHOTS_25D: Readonly<Record<string, CameraShot>> = {
  gatehouse: {
    duration: 8.4,
    fromPos: { x: -4.2, y: 4.4, z: 7.6 },
    toPos: { x: -2.8, y: 3.75, z: 6.1 },
    fromTarget: { x: 0, y: 0.9, z: -0.2 },
    toTarget: { x: 0.28, y: 0.96, z: 0 },
    fromFov: 34,
    toFov: 30,
    fromHeight: 6,
    toHeight: 5.2,
  },
  courtyard: {
    duration: 8.8,
    fromPos: { x: 3.6, y: 4.55, z: 7.8 },
    toPos: { x: 2.35, y: 3.65, z: 5.75 },
    fromTarget: { x: 0, y: 0.9, z: 0 },
    toTarget: { x: 0.35, y: 1.0, z: 0.1 },
    fromFov: 34,
    toFov: 29,
    fromHeight: 5.8,
    toHeight: 4.9,
  },
  ending_vigil: {
    duration: 5.5,
    fromPos: { x: -3.4, y: 4.15, z: 6.8 },
    toPos: { x: -4.1, y: 4.85, z: 7.9 },
    fromTarget: { x: 0.1, y: 1.0, z: -0.1 },
    toTarget: { x: 0, y: 1.05, z: -0.2 },
    fromFov: 31,
    toFov: 34,
    fromHeight: 5.5,
    toHeight: 6.1,
  },
  ending_escape: {
    duration: 5.5,
    fromPos: { x: 2.6, y: 3.8, z: 6.2 },
    toPos: { x: -3.2, y: 5.0, z: 8.6 },
    fromTarget: { x: 0.1, y: 0.95, z: 0 },
    toTarget: { x: -0.2, y: 1.0, z: -0.3 },
    fromFov: 30,
    toFov: 36,
    fromHeight: 5.1,
    toHeight: 6.4,
  },
  ending_truth: {
    duration: 5.5,
    fromPos: { x: -3.0, y: 4.2, z: 7.0 },
    toPos: { x: 2.2, y: 3.3, z: 5.2 },
    fromTarget: { x: 0.3, y: 1.0, z: 0 },
    toTarget: { x: 0.55, y: 1.15, z: 0.2 },
    fromFov: 33,
    toFov: 28,
    fromHeight: 5.8,
    toHeight: 4.6,
  },
};

const SHOTS_3D: Readonly<Record<string, CameraShot>> = {
  gatehouse: {
    duration: 8.4,
    fromPos: { x: -1.8, y: 1.65, z: 6.8 },
    toPos: { x: -0.45, y: 1.35, z: 4.4 },
    fromTarget: { x: 0.1, y: 1.0, z: 0 },
    toTarget: { x: 0.25, y: 1.05, z: 0 },
    fromFov: 46,
    toFov: 38,
    fromHeight: 6,
    toHeight: 5.2,
  },
  courtyard: {
    duration: 8.8,
    fromPos: { x: 0.2, y: 1.8, z: 7.2 },
    toPos: { x: 1.3, y: 1.32, z: 4.0 },
    fromTarget: { x: 0.1, y: 0.95, z: 0 },
    toTarget: { x: 0.35, y: 1.0, z: 0.1 },
    fromFov: 45,
    toFov: 37,
    fromHeight: 5.8,
    toHeight: 4.9,
  },
  ending_vigil: {
    duration: 5.5,
    fromPos: { x: -1.1, y: 1.4, z: 4.8 },
    toPos: { x: -1.7, y: 1.85, z: 6.8 },
    fromTarget: { x: 0.2, y: 1.1, z: -0.1 },
    toTarget: { x: 0, y: 1.25, z: -0.4 },
    fromFov: 40,
    toFov: 45,
    fromHeight: 5.5,
    toHeight: 6.1,
  },
  ending_escape: {
    duration: 5.5,
    fromPos: { x: 0.4, y: 1.35, z: 4.4 },
    toPos: { x: -1.4, y: 2.0, z: 7.6 },
    fromTarget: { x: 0.1, y: 1.0, z: 0 },
    toTarget: { x: 0, y: 1.0, z: 0 },
    fromFov: 40,
    toFov: 48,
    fromHeight: 5.1,
    toHeight: 6.4,
  },
  ending_truth: {
    duration: 5.5,
    fromPos: { x: -0.8, y: 1.65, z: 6.2 },
    toPos: { x: 0.5, y: 1.3, z: 3.4 },
    fromTarget: { x: 0.4, y: 1.0, z: 0.1 },
    toTarget: { x: 0.58, y: 1.18, z: 0.2 },
    fromFov: 44,
    toFov: 34,
    fromHeight: 5.8,
    toHeight: 4.6,
  },
};

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

function clamp(v: number, lo: number, hi: number): number {
  return v < lo ? lo : v > hi ? hi : v;
}

function easeInOut(u: number): number {
  const c = clamp(u, 0, 1);
  return c < 0.5 ? 2 * c * c : 1 - 2 * (1 - c) * (1 - c);
}

function lerpNum(a: number, b: number, u: number): number {
  return a + (b - a) * u;
}

function lerpVec3(a: Vec3Tuple, b: Vec3Tuple, u: number): Vector3 {
  return {
    x: lerpNum(a.x, b.x, u),
    y: lerpNum(a.y, b.y, u),
    z: lerpNum(a.z, b.z, u),
  };
}

function readNum(world: World, name: string): number {
  const value = og.story.get(world, name);
  return typeof value === "number" ? value : 0;
}

function readBool(world: World, name: string): boolean {
  return og.story.get(world, name) === true;
}

function emptyRuntimeState(): FilmRuntimeState {
  return {
    ambientCooldown: 0,
    qtePromptedNode: "",
    lastPendingChoice: -1,
    toastTitle: "",
    toastDetail: "",
    toastTone: "",
    toastTtl: 0,
    qteGrade: "",
  };
}

function filmRuntimeStore(world: World) {
  const scope = og.ui.scope(world, "film");
  return { scope, state: scope.writable<FilmRuntimeState>("runtime", emptyRuntimeState()) };
}

function ambientRateForNode(node: string): number {
  if (node === "ending_truth") return 1.18;
  if (node === "ending_vigil") return 0.88;
  if (node === "ending_escape") return 0.82;
  if (node === "courtyard") return 1.05;
  if (node === "gatehouse") return 1.0;
  return 0.92;
}

function orbNamesForNode(node: string): readonly [orb: string, halo: string] {
  if (node === "ending_vigil") return ["vigil-lantern-orb", "vigil-lantern-halo"];
  if (node === "ending_escape") return ["escape-lantern-orb", "escape-lantern-halo"];
  if (node === "ending_truth") return ["truth-lantern-orb", "truth-lantern-halo"];
  return ["lantern-orb", "lantern-halo"];
}

function applyFilmCamera(world: World, node: string, segTime: number): void {
  const table = kitForm === "2d" ? SHOTS_2D : kitForm === "2.5d" ? SHOTS_25D : SHOTS_3D;
  const shot = table[node];
  if (!shot) return;
  const camRes = world.resource(og.Camera);
  if (!camRes.ok) return;
  const camera = camRes.value;
  const u = easeInOut(shot.duration > 0 ? segTime / shot.duration : 1);
  const pos = lerpVec3(shot.fromPos, shot.toPos, u);
  camera.position = pos;
  if (kitForm === "2d") {
    camera.orthographic = true;
    camera.height = lerpNum(shot.fromHeight, shot.toHeight, u);
    camera.quaternion = { x: 0, y: 0, z: 0, w: 1 };
  } else {
    camera.orthographic = false;
    camera.fov = lerpNum(shot.fromFov, shot.toFov, u);
    camera.lookAt(lerpVec3(shot.fromTarget, shot.toTarget, u));
  }
}

function syncFilmHud(world: World, rt: FilmRuntimeState): void {
  const store = filmHudStore(world);
  const scope = og.ui.scope(world, "film");
  const prev = scope.get(store);
  const flow = og.flow.current(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  const showToast = rt.toastTtl > 0;
  const next = {
    chapter: view?.chapter ?? "",
    trust: readNum(world, "trust"),
    clue: readBool(world, "clue"),
    steady: readBool(world, "steady"),
    qteGrade: rt.qteGrade,
    toastTitle: showToast ? rt.toastTitle : "",
    toastDetail: showToast ? rt.toastDetail : "",
    toastTone: showToast ? rt.toastTone : ("" as FilmToastTone),
  };
  if (
    next.chapter !== prev.chapter
    || next.trust !== prev.trust
    || next.clue !== prev.clue
    || next.steady !== prev.steady
    || next.qteGrade !== prev.qteGrade
    || next.toastTitle !== prev.toastTitle
    || next.toastDetail !== prev.toastDetail
    || next.toastTone !== prev.toastTone
  ) {
    must(store.set(next));
  }
}

const Film = defineSystem(
  "Film",
  {
    reads: [og.FlowChoice, og.FlowInspected, og.FlowQteResult, og.FlowSegment, og.WorldRestored],
    writes: [og.Transform, og.Camera],
  },
  (_q, time, world) => {
    const rtStore = filmRuntimeStore(world);
    let rt: FilmRuntimeState = { ...rtStore.scope.get(rtStore.state) };

    if (world.events(og.WorldRestored).length) {
      rt = emptyRuntimeState();
    }

    for (const seg of world.events(og.FlowSegment)) {
      rt.qteGrade = "";
      rt.qtePromptedNode = "";
      rt.lastPendingChoice = -1;
      rt.toastTtl = 0;
      rt.toastTitle = "";
      rt.toastDetail = "";
      rt.toastTone = "";
      if (seg.node === "ending_truth") playFilmCue(world, "endingTruth");
      else if (seg.node === "ending_vigil") playFilmCue(world, "endingVigil");
      else if (seg.node === "ending_escape") playFilmCue(world, "endingEscape");
    }

    for (const ev of world.events(og.FlowInspected)) {
      if (ev.hotspot === "seal" || ev.hotspot === "plinth") {
        must(og.story.set(world, "clue", true));
        must(og.story.set(world, "trust", readNum(world, "trust") + 1));
        rt.toastTitle = ev.hotspot === "seal" ? "film.toast.clue.seal.title" : "film.toast.clue.plinth.title";
        rt.toastDetail = ev.hotspot === "seal" ? "film.toast.clue.seal.detail" : "film.toast.clue.plinth.detail";
        rt.toastTone = "clue";
        rt.toastTtl = TOAST_DURATION_S;
        playFilmCue(world, "clue");
        og.camera.punch(world, 0.04);
      }
    }

    for (const ev of world.events(og.FlowQteResult)) {
      rt.qteGrade = ev.grade;
      if (ev.grade === "perfect") {
        rt.toastTitle = "film.toast.qte.perfect.title";
        rt.toastDetail = "film.toast.qte.hit.detail";
        rt.toastTone = "good";
        rt.toastTtl = TOAST_DURATION_S;
        playFilmCue(world, "qtePerfect");
        og.camera.punch(world, 0.07);
      } else if (ev.grade === "good") {
        rt.toastTitle = "film.toast.qte.good.title";
        rt.toastDetail = "film.toast.qte.hit.detail";
        rt.toastTone = "good";
        rt.toastTtl = TOAST_DURATION_S;
        playFilmCue(world, "qteGood");
        og.camera.punch(world, 0.05);
      } else if (ev.grade === "miss") {
        rt.toastTitle = "film.toast.qte.miss.title";
        rt.toastDetail = "film.toast.qte.miss.detail";
        rt.toastTone = "miss";
        rt.toastTtl = TOAST_DURATION_S;
        playFilmCue(world, "qteMiss");
        og.camera.shake(world, 0.22);
      }
    }

    for (const ev of world.events(og.FlowChoice)) {
      if (!ev.timedOut && rt.lastPendingChoice < 0) {
        playFilmCue(world, "choice");
      }
    }

    const flow = og.flow.current(world);
    const view = flow === null ? null : og.flow.view(world, flow);
    const playing = Boolean(view && !view.paused && !view.ended);

    if (playing && view) {
      if (rt.toastTtl > 0) {
        rt.toastTtl = Math.max(0, rt.toastTtl - time.scaledDt);
      }

      // Subtle deterministic ambient pulse while playing.
      rt.ambientCooldown -= time.scaledDt;
      if (rt.ambientCooldown <= 0) {
        playFilmCue(world, "ambient", { playbackRate: ambientRateForNode(view.node) });
        rt.ambientCooldown = AMBIENT_INTERVAL_S;
      }

      // Crisp QTE alert ping when a segment's QTE prompt first opens.
      if (view.qtes.length > 0 && rt.qtePromptedNode !== view.node) {
        rt.qtePromptedNode = view.node;
        playFilmCue(world, "qtePrompt");
      }

      // Tactile choice click when player picks a choice before the cut.
      const pending = view.window?.pending ?? -1;
      if (pending >= 0 && pending !== rt.lastPendingChoice) {
        rt.lastPendingChoice = pending;
        playFilmCue(world, "choice");
      }

      // Form-aware deterministic camera framing for live scenes (2D / 2.5D / 3D).
      applyFilmCamera(world, view.node, view.time);

      // Smooth deterministic floating bob + luminous breathing pulse on active lantern orb.
      const [orbName, haloName] = orbNamesForNode(view.node);
      const orb = world.find(orbName) ?? world.find("lantern-orb");
      if (orb !== null) {
        const tr = world.get(orb, og.Transform);
        if (tr.ok) {
          const baseScale =
            view.node === "ending_truth" ? 1.22
              : view.node === "ending_vigil" ? 1.04
                : view.node === "ending_escape" ? 0.76
                  : 1.0;
          const pulse = baseScale + 0.12 * math.sin(view.time * 2.6);
          const bob = 0.06 * math.sin(view.time * 2.2);
          must(world.set(orb, og.Transform, {
            ...tr.value,
            position: { x: tr.value.position.x, y: ORB_BASE_Y + bob, z: tr.value.position.z },
            scale: { x: pulse, y: pulse, z: pulse },
          }));
        }
      }

      // Companion halo breath on layered 2D stages.
      const halo = world.find(haloName) ?? world.find("lantern-halo");
      if (halo !== null) {
        const htr = world.get(halo, og.Transform);
        if (htr.ok) {
          const haloPulse = 1.0 + 0.08 * math.sin(view.time * 2.6);
          must(world.set(halo, og.Transform, {
            ...htr.value,
            scale: { x: haloPulse, y: haloPulse, z: haloPulse },
          }));
        }
      }
    }

    must(rtStore.state.set(rt));
    syncFilmHud(world, rt);
  },
);

export default og.game({
  states: shellStates,
  systems: [Shell, Film],
  start(world) {
    warmFilmAudio(world);
    must(
      og.input.defineAction(world, {
        name: "film.react",
        label: "film.react",
        kind: "button",
        actionMap: "gameplay",
        bindings: [{ control: "Space" }, { control: "KeyE" }, { control: "pad.a" }],
      }),
    );
    const rt = emptyRuntimeState();
    must(filmRuntimeStore(world).state.set(rt));
    startShell(world);
    syncFilmHud(world, rt);
  },
  ui(world) {
    mountShell(world, () => renderFilmHud(world));
  },
  commands: {
    ...shellCommands,
    kit_new: (world) => sendShell(world, "new"),
    kit_leave(world) {
      const flow = og.flow.current(world);
      if (flow === null) throw new Error("No film is playing");
      must(og.flow.choose(world, flow, 1));
    },
    kit_choose(world, args) {
      const flow = og.flow.current(world);
      if (flow === null) throw new Error("No film is playing");
      const index = Number(args[0]);
      if (!Number.isInteger(index) || index < 0) throw new Error("kit_choose needs a non-negative choice index");
      must(og.flow.choose(world, flow, index));
    },
    kit_inspect(world, args) {
      const flow = og.flow.current(world);
      if (flow === null) throw new Error("No film is playing");
      const hotspot = args[0] ?? "";
      if (!hotspot) throw new Error("kit_inspect needs a hotspot id");
      must(og.flow.inspect(world, flow, hotspot));
    },
    kit_jump(world, args) {
      const node = args[0] ?? "";
      if (!node) throw new Error("kit_jump needs a node id");
      sendShell(world, "flow-play", node);
    },
    kit_skip(world) {
      const flow = og.flow.current(world);
      if (flow === null) throw new Error("No film is playing");
      must(og.flow.skip(world, flow));
    },
  },
  facts(world) {
    const flow = og.flow.current(world);
    const view = flow === null ? null : og.flow.view(world, flow);
    const stores = shellStores(world);
    const progress = stores.scope.get(stores.flowProgress);
    const hud = og.ui.scope(world, "film").get(filmHudStore(world));
    const node = view?.node ?? "";
    const ending = view?.ending ?? "";
    const confront = view?.choices.find((c) => c.id === "confront");
    const parley = view?.choices.find((c) => c.id === "parley");
    const [orbName] = orbNamesForNode(node);
    const orb = world.find(orbName) ?? world.find("lantern-orb");
    const orbTr = orb !== null ? world.get(orb, og.Transform) : null;
    const camRes = world.resource(og.Camera);
    return {
      flow: flow === null ? 0 : 1,
      window: view?.window && !view.window.locked ? 1 : 0,
      ended: view?.ended ? 1 : 0,
      trust: readNum(world, "trust"),
      clue: readBool(world, "clue") ? 1 : 0,
      steady: readBool(world, "steady") ? 1 : 0,
      node_opening: node === "opening" ? 1 : 0,
      node_gatehouse: node === "gatehouse" ? 1 : 0,
      node_courtyard: node === "courtyard" ? 1 : 0,
      left: node === "courtyard" ? 1 : 0,
      ending_vigil: node === "ending_vigil" || ending === "film.ending.vigil" ? 1 : 0,
      ending_escape: node === "ending_escape" || ending === "film.ending.escape" ? 1 : 0,
      ending_truth: node === "ending_truth" || ending === "film.ending.truth" ? 1 : 0,
      parley_enabled: parley?.enabled ? 1 : 0,
      confront_enabled: confront?.enabled ? 1 : 0,
      qte_active: view && view.qtes.length > 0 ? 1 : 0,
      qte_done: view && view.qtes.some((q) => q.done) ? 1 : 0,
      qte_perfect: hud.qteGrade === "perfect" ? 1 : 0,
      toast_active: hud.toastTitle !== "" ? 1 : 0,
      orb_y_mm: orbTr?.ok ? Math.round(orbTr.value.position.y * 1000) : 0,
      orb_scale_mm: orbTr?.ok ? Math.round(orbTr.value.scale.x * 1000) : 0,
      camera_ortho: camRes.ok && camRes.value.orthographic ? 1 : 0,
      camera_y_cm: camRes.ok ? Math.round(camRes.value.position.y * 100) : 0,
      seen_count: progress.seen.length,
      endings_count: Object.keys(progress.endings).length,
      shell_gallery: stores.scope.get(stores.view) === "gallery" ? 1 : 0,
    };
  },
});
