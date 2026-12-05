// The game UI's contract: the keys and a pad reach every screen with a
// visible focus, every screen's text fits in English and in Chinese, and a
// frame of the village with its HUD stays inside its budget.
import { expect, test } from "bun:test";
import { runPlaytest, type PlaytestRun } from "@origingame/engine/playtest";
import { checkUi } from "@origingame/engine/ui-check";
import { SCREENS } from "../lib/screens.ts";

// A tap: down, then up three ticks later.
const key = (t: number, code: string) => [`${t}:key_down:${code}`, `${(t + 0.05).toFixed(2)}:key_up:${code}`];
const pad = (t: number, buttons: string) => [`${t}:gamepad:${buttons}`, `${(t + 0.05).toFixed(2)}:gamepad:-`];
// Beside Sable's stall and the healer, facing them.
const AT_STALL = "teleport:kit-player:-7.2,0.78,-2.3";
const AT_HEALER = "teleport:kit-player:0.2,0.78,-0.2";

interface Dump { elements: Array<{ name: string; kind: string; text: string; states: string[] }> }
const focused = (run: PlaytestRun, name: string) =>
  run.json<Dump>(`${name}.json`).elements.filter((e) => e.states.includes("focused")).map((e) => e.name);
const texts = (run: PlaytestRun, name: string) =>
  run.json<Dump>(`${name}.json`).elements.filter((e) => e.kind === "text").map((e) => e.text);

/**
 * The same walk through every screen, by whichever device `tap` presses:
 * title, main menu, settings and its second page, back, New Game, the
 * satchel, Sable's stall (moving between offers, buying one), pause and
 * the healer's dialogue. `b` names the device's buttons.
 */
function walk(tap: (t: number, b: string) => string[], b: Record<string, string>): string {
  return [
    ...tap(0.3, b.confirm!), "0.55:dump_ui:menu.json",
    ...tap(0.6, b.down!), "0.75:dump_ui:menu-down.json",
    ...tap(0.8, b.confirm!), "1.0:dump_ui:settings.json",
    ...tap(1.05, b.tabNext!), "1.25:dump_ui:settings-display.json",
    ...tap(1.3, b.back!), "1.5:dump_ui:menu-back.json",
    ...tap(1.7, b.confirm!),
    "3.2:expect:state:health==6",
    ...tap(3.3, b.bag!), "3.5:expect:state:bagOpen==1", "3.5:dump_ui:satchel.json",
    ...tap(3.6, b.back!), "3.8:expect:state:bagOpen==0", "3.8:dump_ui:satchel-closed.json",
    `3.85:${AT_STALL}`,
    ...tap(4.0, b.interact!), "4.2:expect:state:shopOpen==1", "4.2:dump_ui:shop.json",
    ...tap(4.3, b.right!), "4.45:dump_ui:shop-right.json",
    ...tap(4.5, b.confirm!), "4.7:expect:state:gold==228",
    ...tap(4.75, b.back!), "4.95:expect:state:shopOpen==0", "4.95:dump_ui:shop-closed.json",
    ...tap(5.0, b.pause!), "5.2:dump_ui:pause.json",
    ...tap(5.3, b.confirm!), "5.5:dump_ui:resumed.json",
    `5.55:${AT_HEALER}`,
    ...tap(5.7, b.interact!), "5.9:expect:state:dialogueOpen==1", "5.9:dump_ui:dialogue.json",
    "6.0:quit",
  ].join(";");
}

function expectWalk(run: PlaytestRun, device: string) {
  expect(run.quit, `${device}: the walk reached its end`).toBe(true);
  expect(focused(run, "menu"), `${device}: the main menu opens on New Game`).toContain("New Game");
  expect(focused(run, "menu-down"), `${device}: down moves to Settings`).toContain("Settings");
  expect(texts(run, "settings"), `${device}: Settings shows its General page`).toContain("Language & Text");
  expect(texts(run, "settings-display"), `${device}: the next page is Display`).toContain("Interface style");
  expect(texts(run, "menu-back"), `${device}: back returns to the main menu`).toContain("New Game");
  expect(focused(run, "menu-back").length, `${device}: the main menu has a focus`).toBeGreaterThan(0);
  expect(focused(run, "satchel"), `${device}: the satchel opens on an item`).toContain("Iron Blade");
  expect(texts(run, "satchel-closed"), `${device}: closing the satchel does not pause`).not.toContain("Paused");
  expect(focused(run, "shop"), `${device}: the stall opens on its featured offer`).toContain("Sun Elixir");
  expect(focused(run, "shop-right"), `${device}: right moves to the next offer`).toContain("Silver Herb");
  expect(texts(run, "shop-closed"), `${device}: closing the stall does not pause`).not.toContain("Paused");
  expect(focused(run, "pause"), `${device}: pause opens on Resume`).toContain("Resume");
  expect(texts(run, "resumed"), `${device}: Resume returns to play`).not.toContain("Paused");
  expect(focused(run, "dialogue").length, `${device}: the dialogue focuses a reply`).toBeGreaterThan(0);
}

test("the keys reach every screen with the focus where the player looks", async () => {
  const run = await runPlaytest({
    commands: walk(key, { confirm: "Enter", back: "Escape", up: "ArrowUp", down: "ArrowDown", right: "ArrowRight", tabNext: "KeyE", bag: "KeyI", interact: "KeyE", pause: "Escape" }),
  });
  expectWalk(run, "keyboard");
});

test("a pad reaches every screen with the focus where the player looks", async () => {
  const run = await runPlaytest({
    commands: walk(pad, { confirm: "a", back: "b", up: "up", down: "down", right: "right", tabNext: "rightBumper", bag: "back", interact: "y", pause: "start" }),
  });
  expectWalk(run, "gamepad");
});

test("ui behaviors: a touch presses the menu's entries and picks the stall's offers, replayed", async () => {
  const touch = (t: number, text: string) => [`${t}:move_to_text:=${text}`, `${(t + 0.02).toFixed(2)}:touch_start`, `${(t + 0.04).toFixed(2)}:touch_end`];
  const run = await runPlaytest({
    runs: 2,
    commands: [
      ...key(0.3, "Enter"),
      ...touch(0.6, "Settings"), "0.85:dump_ui:touch-settings.json",
      ...key(0.9, "Escape"),
      ...touch(1.1, "New Game"),
      "2.7:expect:state:health==6",
      `2.75:${AT_STALL}`,
      ...key(2.9, "KeyE"), "3.1:expect:state:shopOpen==1",
      ...touch(3.2, "Silver Herb"), "3.4:dump_ui:touch-shop.json",
      "3.45:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(texts(run, "touch-settings"), "a touch on Settings opens it").toContain("Language & Text");
  expect(focused(run, "touch-shop"), "a touch on an offer picks it").toContain("Silver Herb");
  expect(run.hashes[1]).toBe(run.hashes[0]!);
});

test("every screen's text fits in English and in Chinese", async () => {
  // Each declared screen (project.ts, one per screen and locale).
  const screens = Object.entries(SCREENS);
  // Each read where its capture shoots it.
  const script = ([name, commands]: [string, string]) => {
    const shot = commands.split(";").find((s) => s.endsWith(":screenshot"))!;
    const at = Number(shot.split(":")[0]);
    return `${commands.replace(shot, `${at}:dump_ui:${name}.uicheck.json`)};${(at + 0.1).toFixed(2)}:quit`;
  };
  const [first, ...rest] = screens;
  const run = await runPlaytest({ commands: script(first!), then: rest.map((s) => ({ commands: script(s) })) });
  const runs = [run, ...run.then];
  const found = screens.flatMap(([name], i) =>
    checkUi(runs[i]!, name, { cell: { locale: name.endsWith("-zh") ? "zh" : "en" } })
      .filter((f) => f.rule === "text-cut" || f.rule === "text-truncated")
      .map((f) => `${name}: ${f.rule} ${f.paths[0]}: ${f.measured}`));
  expect(screens.length).toBe(22);
  expect(found).toEqual([]);
});

test("the village with its HUD holds 30 fps at its worst at 1280x720", async () => {
  // A stroll across the square past the guardian: the scene, the HUD and
  // the overhead bars drawn every frame. Measured on an L4 (frames without a
  // renderer are unchecked, never passed). Perf build on the L4: p50 15.3 ms,
  // p95 29.9 ms; the ceiling is a 30 fps floor.
  const run = await runPlaytest({
    size: "1280x720",
    commands: ["0.1:kit_new", "2:key_down:KeyW", "4:key_down:KeyD", "5:key_up:KeyD", "7:key_up:KeyW", "8:quit"].join(";"),
    budget: { frameMs: { p95: 33.3 } },
  });
  expect(run.quit).toBe(true);
});
