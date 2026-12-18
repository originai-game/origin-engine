// The duel's opening shot (content/timelines/intro.ts, og.timeline): while it
// plays, the knight and the revenant are held; its `wake` marker, its end or
// a skip lets them go. Its captions reach the HUD through the Intro resource.
import { bool, defineResource, defineSystem, og, str, type World } from "@origingame/engine";
import { HELD } from "./bodies.ts";
import { must } from "./must.ts";

export const Intro = defineResource("Intro", { started: bool(false), done: bool(false), speaker: str(32), caption: str(128) });

export function startIntro(world: World): void {
  must(og.input.defineAction(world, { name: "skip", label: "Skip", actionMap: "gameplay", bindings: [{ control: "Enter" }, { control: "pad.b" }] }));
  const e = must(world.spawn({ name: "intro", bare: true }));
  must(world.insert(e, og.Timeline, { asset: must(og.load.timeline(world, "base/timelines/intro")) }));
  for (const name of ["knight", "revenant-0"]) must(og.play.tagAdd(world, world.find(name)!, HELD));
}

function release(world: World, intro: { done: boolean }): void {
  if (intro.done) return;
  intro.done = true;
  for (const name of ["knight", "revenant-0"]) must(og.play.tagRemove(world, world.find(name)!, HELD));
  og.assert.reachable("the intro hands over the duel");
}

export const IntroShot = defineSystem(
  "IntroShot",
  { reads: [og.TimelineMarker, og.TimelineEnded, og.Input], writes: [Intro, og.Timeline], state: "session", value: "playing" },
  (_q, _time, world) => {
    const intro = must(world.resource(Intro));
    const e = world.find("intro")!;
    if (!intro.started) {
      intro.started = true;
      must(og.timeline.play(world, e));
    }
    for (const m of world.events(og.TimelineMarker)) if (m.entity === e && m.name === "wake") release(world, intro);
    for (const end of world.events(og.TimelineEnded)) if (end.entity === e) release(world, intro);
    if (!intro.done && og.input.isActionJustPressed(world, "skip")) {
      must(og.timeline.stop(world, e));
      release(world, intro);
    }
    const [line] = og.timeline.captions(world);
    intro.speaker = line?.speaker ?? "";
    intro.caption = line?.text ?? "";
  },
);

export function introFacts(world: World) {
  const intro = must(world.resource(Intro));
  const timeline = must(world.get(world.find("intro")!, og.Timeline));
  return { introDone: intro.done ? 1 : 0, introTime: Number(timeline.time.toFixed(2)), caption: intro.caption };
}
