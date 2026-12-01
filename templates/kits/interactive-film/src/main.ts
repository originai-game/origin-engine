import { defineSystem, og, type World } from "@origingame/engine";
import { Shell, sendShell, shellCommands, shellStates, shellStores, startShell } from "./shell-state.ts";
import { mountShell } from "./shell.tsx";
import { filmHudStore, renderFilmHud } from "./kit-hud.tsx";

function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}

function readNum(world: World, name: string): number {
  const value = og.story.get(world, name);
  return typeof value === "number" ? value : 0;
}

function readBool(world: World, name: string): boolean {
  return og.story.get(world, name) === true;
}

function syncFilmHud(world: World, qteGradeOverride?: string) {
  const store = filmHudStore(world);
  const scope = og.ui.scope(world, "film");
  const prev = scope.get(store);
  const flow = og.flow.current(world);
  const view = flow === null ? null : og.flow.view(world, flow);
  const next = {
    chapter: view?.chapter ?? "",
    trust: readNum(world, "trust"),
    clue: readBool(world, "clue"),
    qteGrade: qteGradeOverride !== undefined ? qteGradeOverride : prev.qteGrade,
  };
  if (
    next.chapter !== prev.chapter
    || next.trust !== prev.trust
    || next.clue !== prev.clue
    || next.qteGrade !== prev.qteGrade
  ) {
    must(store.set(next));
  }
}

const Film = defineSystem(
  "Film",
  { reads: [og.FlowInspected, og.FlowQteResult, og.FlowSegment, og.WorldRestored], writes: [og.Transform] },
  (_q, _time, world) => {
    let qteGrade: string | undefined;
    if (world.events(og.WorldRestored).length) {
      qteGrade = "";
    }
    for (const _seg of world.events(og.FlowSegment)) {
      qteGrade = "";
    }
    for (const ev of world.events(og.FlowInspected)) {
      if ((ev.hotspot === "seal" || ev.hotspot === "plinth") && !readBool(world, "clue")) {
        must(og.story.set(world, "clue", true));
        must(og.story.set(world, "trust", readNum(world, "trust") + 1));
      }
    }
    for (const ev of world.events(og.FlowQteResult)) {
      qteGrade = ev.grade;
    }
    const flow = og.flow.current(world);
    const view = flow === null ? null : og.flow.view(world, flow);
    const orb = world.find("lantern-orb");
    if (orb !== null && view && !view.paused) {
      const tr = world.get(orb, og.Transform);
      if (tr.ok) {
        const base = view.node === "ending_truth" ? 1.18 : view.node === "ending_escape" ? 0.78 : 1.0;
        const pulse = base + 0.12 * Math.sin(view.time * 2.4);
        tr.value.scale = { x: pulse, y: pulse, z: pulse };
      }
    }
    syncFilmHud(world, qteGrade);
  },
);

export default og.game({
  states: shellStates,
  systems: [Shell, Film],
  start(world) {
    must(
      og.input.defineAction(world, {
        name: "film.react",
        label: "film.react",
        kind: "button",
        actionMap: "gameplay",
        bindings: [{ control: "Space" }, { control: "KeyE" }, { control: "pad.a" }],
      }),
    );
    startShell(world);
    syncFilmHud(world, "");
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
      confront_enabled: confront?.enabled ? 1 : 0,
      qte_active: view && view.qtes.length > 0 ? 1 : 0,
      qte_done: view && view.qtes.some((q) => q.done) ? 1 : 0,
      qte_perfect: hud.qteGrade === "perfect" ? 1 : 0,
      seen_count: progress.seen.length,
      endings_count: Object.keys(progress.endings).length,
      shell_gallery: stores.scope.get(stores.view) === "gallery" ? 1 : 0,
    };
  },
});
