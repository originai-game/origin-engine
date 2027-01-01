// Held in a hand, the game offers what it offers at a desk: a button under
// the thumb for each thing the player does, a way to pause, and screens that
// lie whole inside the glass.
import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";

interface Element { readonly id?: string; readonly text?: string; readonly name?: string; readonly x: number; readonly y: number; readonly width: number; readonly height: number }
interface Dump { readonly elements: readonly Element[] }

const shown = (dump: Dump) => dump.elements.filter((e) => e.width > 0 && e.height > 0);
const buttons = (dump: Dump) => shown(dump).flatMap((e) => (e.id?.startsWith("touch-") ? [e.id.slice(6)] : [])).sort();
const texts = (dump: Dump) => shown(dump).flatMap((e) => (e.text ? [e.text] : []));
const outside = (dump: Dump, width: number, height: number) =>
  shown(dump).filter((e) => (e.text || e.id) && (e.x < -0.5 || e.y < -0.5 || e.x + e.width > width + 0.5 || e.y + e.height > height + 0.5)).map((e) => e.text ?? e.id);

test("the HUD puts what a game's keys do under the thumb, and leaves out what no player is told of", async () => {
  const run = await runPlaytest({
    size: "844x390",
    commands: timeline([
      [0.1, "touch:1:down:420,60"],
      [0.16, "touch:1:up:420,60"],
      [0.4, "dump_ui:own.json"],
      [0.5, "touch:1:down:touch-strike"],
      [0.6, "touch:1:up:touch-strike"],
      [0.7, "touch:1:down:touch-guard"],
      [0.8, "touch:1:up:touch-guard"],
      [0.9, "expect:state:strike==1"],
      [0.9, "expect:state:guard==1"],
      [1.4, "hud:chosen"],
      [1.7, "dump_ui:chosen.json"],
      [1.8, "hud:none"],
      [2.1, "dump_ui:none.json"],
      [2.2, "touch:1:down:touch-pause"],
      [2.3, "touch:1:up:804,40"],
      [2.5, "expect:state:screen==paused"],
      [2.6, "quit"],
    ]),
  });
  const own = run.json<Dump>("own.json");
  // The stick, the game's own horn once, and what is left of its actions.
  expect(buttons(own)).toEqual(["guard", "horn", "move", "pause", "strike"]);
  // A button without a picture says its action's label, through the string table when it names one there.
  expect(texts(own)).toContain("Strike");
  // The socket drawn in a place is the button now, with its wait, and stands under the thumb alone.
  expect(texts(own).filter((s) => s === "3")).toHaveLength(1);
  const guard = shown(own).find((e) => e.id === "touch-guard")!;
  expect(guard.x + guard.width).toBeGreaterThan(844 - 160);
  expect(guard.y).toBeGreaterThan(195);

  const chosen = run.json<Dump>("chosen.json");
  expect(buttons(chosen)).toEqual(["horn", "move"]);
  expect(shown(chosen).some((e) => e.id === "guard")).toBe(true);
  expect(buttons(run.json<Dump>("none.json"))).toEqual(["pause"]);
});

test("a game with one screen has its HUD without a screen stack", async () => {
  const run = await runPlaytest({ size: "844x390", commands: timeline([[0.1, "hud:bare"], [0.2, "touch:1:down:420,60"], [0.3, "touch:1:up:420,60"], [0.6, "dump_ui:bare.json"], [0.7, "quit"]]) });
  const bare = run.json<Dump>("bare.json");
  expect(texts(bare)).toContain("Distance");
  // What the game's own controls drove is the HUD's to offer now they are gone.
  expect(buttons(bare)).toEqual(["ask", "guard", "horn", "lamp", "move", "pause", "strike"]);
});

test("a car is driven by the thumbs, with nothing said of them, and a bar too wide for a hand is whole in it", async () => {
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
  expect(buttons(car)).toEqual(["gas", "look", "pause", "steer-less", "steer-more"]);
  const at = (id: string) => shown(car).find((e) => e.id === id)!;
  // Steering lies under the other thumb, left of itself to the left.
  expect(at("touch-steer-less").x + at("touch-steer-less").width).toBeLessThan(at("touch-steer-more").x);
  expect(at("touch-steer-more").x + at("touch-steer-more").width).toBeLessThan(195);
  expect(outside(car, 390, 844)).toEqual([]);
  // The bar lies beside the pause button, not under it.
  expect(at("fuel").x + at("fuel").width).toBeLessThanOrEqual(at("touch-pause").x);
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

test("at a desk the HUD draws no buttons and its sockets stand in their places", async () => {
  const run = await runPlaytest({ size: "1280x720", commands: timeline([[0.1, "key_down:KeyJ"], [0.2, "key_up:KeyJ"], [0.4, "dump_ui:desk.json"], [0.5, "quit"]]) });
  const desk = run.json<Dump>("desk.json");
  expect(buttons(desk).filter((b) => b !== "horn")).toEqual([]);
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
