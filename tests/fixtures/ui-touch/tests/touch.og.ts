// Held in a hand, the game has the touch controls it drew and none of the
// engine's, and its screens lie whole inside the glass.
import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";

interface Element { readonly id?: string; readonly text?: string; readonly name?: string; readonly x: number; readonly y: number; readonly width: number; readonly height: number }
interface Dump { readonly elements: readonly Element[] }

const shown = (dump: Dump) => dump.elements.filter((e) => e.width > 0 && e.height > 0);
const buttons = (dump: Dump) => shown(dump).flatMap((e) => (e.id?.startsWith("touch-") ? [e.id.slice(6)] : [])).sort();
const texts = (dump: Dump) => shown(dump).flatMap((e) => (e.text ? [e.text] : []));
const outside = (dump: Dump, width: number, height: number) =>
  shown(dump).filter((e) => (e.text || e.id) && (e.x < -0.5 || e.y < -0.5 || e.x + e.width > width + 0.5 || e.y + e.height > height + 0.5)).map((e) => e.text ?? e.id);

test("a phone has the controls the game drew and no others, and a control over the camera's drag keeps its finger", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: timeline([
      [0.1, "touch:1:down:420,60"],
      [0.2, "touch:1:up:420,60"],
      [0.5, "dump_ui:own.json"],
      [0.6, "touch:1:down:swing"],
      [0.7, "touch:1:up:swing"],
      [0.9, "expect:state:strike==1"],
      // The lamp lies on the right half, which turns the camera; a finger that came down on it does not.
      [1.0, "touch:1:down:lamp"],
      [1.1, "touch:1:move:600,120"],
      [1.1, "expect:state:turned==0"],
      [1.2, "touch:1:up:600,120"],
      [1.3, "touch:1:down:600,120"],
      [1.4, "touch:1:move:640,120"],
      [1.5, "expect:state:turned>0"],
      [1.6, "touch:1:up:640,120"],
      [1.7, "hud:bare"],
      [2.0, "dump_ui:bare.json"],
      [2.1, "hud:chosen"],
      [2.4, "dump_ui:chosen.json"],
      [2.5, "hud:own"],
      [2.8, "touch:1:down:touch-pause"],
      [2.9, "touch:1:up:804,40"],
      [3.1, "expect:state:screen==paused"],
      [3.2, "quit"],
    ]),
  });
  const own = run.json<Dump>("own.json");
  expect(buttons(own)).toEqual(["look", "pause"]);
  const bare = run.json<Dump>("bare.json");
  expect(texts(bare)).toContain("Distance");
  expect(buttons(bare)).toEqual(["look"]);
  // Given its actions, a stick and a pause, it lays out those the skin has a part for.
  expect(buttons(run.json<Dump>("chosen.json"))).toEqual(["horn"]);
});

test("with a thumb on the stick or turning the camera, another finger presses a button, the pause and a menu entry", async () => {
  await runPlaytest({
    size: "844x390",
    commands: timeline([
      [0.1, "touch:1:down:420,60"],
      [0.2, "touch:1:up:420,60"],
      [0.5, "touch_move_to:stick"],
      [0.5, "touch_start"],
      [0.6, "touch_move:96,250"],
      [0.7, "expect:state:moved>0"],
      [0.8, "touch:1:down:lamp"],
      [0.9, "expect:state:lit==0"],
      [1.0, "touch:1:up:lamp"],
      [1.1, "expect:state:lit==1"],
      // Slid off before it lifts, it presses nothing.
      [1.2, "touch:1:down:lamp"],
      [1.3, "touch:1:move:420,60"],
      [1.4, "touch:1:up:420,60"],
      [1.5, "expect:state:lit==1"],
      // The other way round: the button's finger came down first on the glass.
      [1.6, "touch_end"],
      [1.7, "touch:1:down:700,120"],
      [1.8, "touch:1:move:720,120"],
      [1.9, "touch:2:down:lamp"],
      [2.0, "touch:2:up:lamp"],
      [2.1, "expect:state:lit==2"],
      [2.2, "touch:2:down:touch-pause"],
      [2.3, "touch:2:up:804,40"],
      [2.5, "expect:state:screen==paused"],
      [3.0, "touch:2:down:resume"],
      [3.1, "touch:2:up:resume"],
      [3.4, "expect:state:screen==playing"],
      [3.5, "quit"],
    ]),
  });
});

test("a car is driven by the thumbs, on the pair the game placed, and a bar too wide for a hand is whole in it", async () => {
  const run = await runPlaytest({ size: "390x844", commands: timeline([
    [0.1, "hud:dash"],
    [0.1, "show:driving"],
    [0.3, "touch:1:down:200,600"],
    [0.4, "touch:1:up:200,600"],
    [0.7, "dump_ui:car.json"],
    [0.8, "touch:1:down:touch-gas"],
    [0.8, "touch:2:down:touch-steer-less"],
    [0.9, "expect:state:gas==1"],
    [0.9, "expect:state:steer==-1"],
    [1.0, "touch:2:up:touch-steer-less"],
    [1.1, "touch:2:down:touch-steer-more"],
    [1.2, "expect:state:steer==1"],
    [1.3, "quit"],
  ]) });
  const car = run.json<Dump>("car.json");
  expect(buttons(car)).toEqual(["gas", "look", "steer-less", "steer-more"]);
  const at = (id: string) => shown(car).find((e) => e.id === id)!;
  expect(outside(car, 390, 844)).toEqual([]);
  expect(at("fuel").width).toBeLessThan(390);
});

test("held upright, a bar and a row of sockets stand one under the other and push no word off the glass", async () => {
  const run = await runPlaytest({ size: "390x844", commands: timeline([[0.1, "hud:fight"], [0.3, "touch:1:down:200,600"], [0.4, "touch:1:up:200,600"], [0.7, "dump_ui:fight.json"], [0.8, "quit"]]) });
  const fight = run.json<Dump>("fight.json");
  expect(outside(fight, 390, 844)).toEqual([]);
  const at = (id: string) => shown(fight).find((e) => e.id === id)!;
  expect(at("skills").y).toBeGreaterThanOrEqual(at("life").y + at("life").height);
  expect(at("wave").y + at("wave").height).toBeLessThanOrEqual(at("life").y);
});

test("on touch a row of hints names no key that is not there", async () => {
  const run = await runPlaytest({ size: "844x390", commands: timeline([[0.1, "touch:1:down:420,60"], [0.2, "touch:1:up:420,60"], [0.5, "dump_ui:hints.json"], [0.6, "quit"]]) });
  const hints = texts(run.json<Dump>("hints.json"));
  expect(hints).toContain("Look closer");
  expect(hints).not.toContain("Swing");
});

test("a menu follows the hand on it from a touch to a key and back", async () => {
  const run = await runPlaytest({ size: "844x390", commands: timeline([
    [0.1, "show:title"],
    [0.5, "dump_ui:before.json"],
    [0.6, "touch:1:down:420,20"],
    [0.7, "touch:1:up:420,20"],
    [0.9, "dump_ui:touched.json"],
    [1.0, "key_down:KeyZ"],
    [1.1, "key_up:KeyZ"],
    [1.3, "dump_ui:keyed.json"],
    [1.4, "quit"],
  ]) });
  expect(texts(run.json<Dump>("before.json"))).toContain("Choose");
  expect(texts(run.json<Dump>("touched.json"))).not.toContain("Choose");
  expect(texts(run.json<Dump>("keyed.json"))).toContain("Choose");
});

test("at a desk no touch control shows and its sockets stand in their places", async () => {
  const run = await runPlaytest({ size: "1280x720", commands: timeline([[0.1, "key_down:KeyJ"], [0.2, "key_up:KeyJ"], [0.4, "dump_ui:desk.json"], [0.5, "quit"]]) });
  const desk = run.json<Dump>("desk.json");
  expect(buttons(desk)).toEqual([]);
  expect(shown(desk).some((e) => e.id === "guard")).toBe(true);
  expect(texts(desk)).toContain("Swing");
});

test("a title and a pause menu laid out for a monitor lie whole on a phone, and at their own size on a monitor", async () => {
  const commands = timeline([[0.1, "show:title"], [0.6, "dump_ui:title.json"], [0.7, "show:paused"], [1.2, "dump_ui:paused.json"], [1.3, "quit"]]);
  const phone = await runPlaytest({ size: "844x390", commands });
  expect(outside(phone.json<Dump>("title.json"), 844, 390)).toEqual([]);
  expect(outside(phone.json<Dump>("paused.json"), 844, 390)).toEqual([]);
  const desk = await runPlaytest({ size: "1280x720", commands });
  expect(shown(desk.json<Dump>("title.json")).find((e) => e.id === "start")!.height).toBe(52);
});
