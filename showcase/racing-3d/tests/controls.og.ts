// The controls: the title in Chinese, the throttle rebound from W to T,
// driving on it and finding it again after a relaunch, the rally's manual
// gearbox shifted with E and Q, and the headlights switched on (L) in the
// race's tunnel.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface UiDump {
  elements: { text?: string; x: number; y: number; width: number; height: number }[];
}
interface Drawn {
  entities: { id: string; reason: string }[];
}

const ALWAYS = ["entity:car:og.Transform.position.y>-1", "state:kmh<250"];
const SIZE = { width: 640, height: 360 };

/** Whether the UI element showing `text` is laid out with a size, wholly on the screen. */
function onScreen(dump: UiDump, text: string): boolean {
  const e = dump.elements.find((el) => el.text === text);
  return e !== undefined && e.width > 0 && e.height > 0 && e.x >= 0 && e.y >= 0 && e.x + e.width <= SIZE.width && e.y + e.height <= SIZE.height;
}

/** How the main camera's last frame took the entity `id` (DrawReason). */
const reason = (dump: Drawn, id: string) => dump.entities.find((e) => e.id === id)?.reason ?? "absent";

describe("controls", () => {
  test("the title in Chinese, then the throttle rebound to T drives the car", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
      invariants: ALWAYS,
      require: ["the player rebinds a control", "the car drives over 20 km/h"],
      budget: budget("prepass", "main", "overlay", "gi-probes"),
      store: "keep",
      commands: [
        "0.3:locale:zh-CN",
        "0.5:expect:state:locale==zh-CN",
        "0.5:dump_ui:title-zh.json",
        "1.5:screenshot:title-zh.png",
        "1.6:locale:en",
        "1.7:rebind:throttle:KeyT",
        "1.8:show:playing",
        "2.0:key_down:KeyW",
        "2.5:expect:state:kmh<1",
        "2.5:key_up:KeyW",
        "2.6:key_down:KeyT",
        "4.5:expect:state:kmh>20",
        "4.6:quit",
      ].join(";"),
      // Relaunched: the rebound throttle comes back from the settings and drives the car.
      then: [{ commands: ["0.5:expect:state:throttleKey==KeyT", "0.5:expect:state:bindingsLoaded==1", "0.6:show:playing", "0.7:key_down:KeyT", "2.5:expect:state:kmh>10", "2.6:quit"].join(";") }],
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const title = run.json<UiDump>("title-zh.json");
    expect(title.elements.map((e) => e.text ?? ""), "the race heading in Chinese").toContain("比赛");
    // The heading in Chinese, laid out on the screen, with a face that has the hanzi (the locale's font pack), not tofu.
    expect(onScreen(title, "山脊拉力赛"), "the title's heading in Chinese on screen").toBe(true);
    expect(run.warnings.filter((w) => w.includes("which no font of the UI has")), "every character drawn has a face").toEqual([]);
    expect(run.then.length).toBe(1);
    run.frame("title-zh.png", () => {
      expect(run.pixels("title-zh.png").width).toBe(SIZE.width);
    });
  });

  test("in the rally, E and Q shift the manual gearbox and L lights the tunnel", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "640x360",
      invariants: ALWAYS,
      require: ["the driver shifts a manual gearbox", "the headlights come on", "the countdown lets the cars go"],
      budget: budget("prepass", "main", "overlay", "gi-probes", "reflection-probes"),
      commands: [
        "0:race:rally:1",
        "0:show:playing",
        "2.0:expect:state:gear==1",
        "4.8:key_down:KeyW",
        "6.5:key_down:KeyE",
        "6.6:key_up:KeyE",
        "7.0:expect:state:gear==2",
        "7.2:key_down:KeyE",
        "7.3:key_up:KeyE",
        "7.6:expect:state:gear==3",
        "7.8:key_down:KeyQ",
        "7.9:key_up:KeyQ",
        "8.2:expect:state:gear==2",
        "8.2:dump_ui:hud.json",
        // Into the tunnel's dark, held on the brakes: the same view without, then with, the lights.
        "8.2:key_up:KeyW",
        "8.3:teleport:car:-27.83,4.6,20.46",
        "8.3:set:car.og.Transform.quaternion=0,-0.5394,0,0.8420",
        "8.3:set:car.og.Velocity.linear=0,0,0",
        "8.3:key_down:Space",
        "8.3:key_down:KeyS",
        "10.0:expect:state:kmh<1",
        "10.0:screenshot:dark.png",
        "10.1:key_down:KeyL",
        "10.2:key_up:KeyL",
        "10.6:expect:state:lights==1",
        "10.6:expect:entity:car/lamp-l:og.SpotLight.intensity>0",
        "10.6:dump_drawn:lit.json",
        "10.6:screenshot:lit.png",
        "10.7:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "the run replays to the same world").toBe(run.hashes[1]);
    const hud = run.json<UiDump>("hud.json").elements.map((e) => e.text ?? "");
    expect(hud, "the gear on the HUD").toContain("2");
    expect(hud).toContain("Gear");
    run.frame(["dark.png", "lit.png"], () => {
      // In the tunnel the lamps light: the car and the tunnel's walls are in the frame they light.
      const lit = run.json<Drawn>("lit.json");
      expect(reason(lit, "car/body"), "the car in view").toBe("drawn");
      expect(reason(lit, "tunnel/roof"), "the tunnel in view").toBe("drawn");
    });
  });
});
