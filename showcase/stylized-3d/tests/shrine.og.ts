import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn {
  entities: { id: string; reason: string }[];
}

describe("sakura shrine stylized 3D showcase", () => {
  test("touch pauses through the screen stack and keyboard play hides the touch button", async () => {
    const run = await runPlaytest({
      size: "844x390",
      budget: budget("prepass", "main", "overlay"),
      commands: [
        "0.05:show:playing",
        "0.3:touch:1:down:400,160", "0.35:touch:1:up:400,160",
        "0.5:dump_ui:touch.json",
        "0.6:touch:1:down:touch-pause", "0.65:touch:1:up:796,48",
        "0.9:expect:state:screen==paused",
        "1:ui:activate:#resume", "1.2:expect:state:screen==playing",
        "1.3:key_down:KeyW", "1.35:key_up:KeyW",
        "1.5:dump_ui:keyboard.json", "1.6:quit",
      ].join(";"),
    });
    const buttons = (file: string) => run.json<{ elements: { id: string }[] }>(file).elements.filter(e => e.id === "touch-pause");
    expect(buttons("touch.json")).toHaveLength(1);
    expect(buttons("keyboard.json")).toHaveLength(0);
  });

  test("live NPR look switching, cloth, softbody, afterimage dash, beam, equipment and audio", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "960x540",
      budget: budget("prepass", "main", "overlay"),
      require: [
        "stylized look switched",
        "heroine dashes with afterimages",
        "spirit blade toggled",
        "spirit beam toggled",
        "cloth banner flutters in wind",
        "soft body spirit orb settles",
      ],
      commands: [
        "0.1:ui:activate:#enter-shrine",
        "0.3:expect:state:clothMotion==0",
        "0.3:expect:state:softCenterY>1",
        "0.5:expect:state:screen==playing",
        "0.5:expect:ui:text:Anime",
        "0.5:expect:state:look==anime",
        "0.5:expect:state:equipped==1",
        "0.5:expect:state:attackPower==25",
        "0.5:dump_drawn:anime.json",
        "0.5:listen:shrine.wav:1",
        "0.5:screenshot:anime.png",
        "0.6:touch_move_to:dash",
        "0.65:touch_start",
        "0.7:touch_end",
        "0.9:expect:state:dashing==1",
        "0.9:dump_ui:cooling.json",
        "0.9:screenshot:dash.png",
        "0.95:touch_start",
        "1:touch_end",
        "1.25:expect:state:dashing==0",
        "1.25:dump_ui:ready.json",
        "1.3:ui:activate:#cycle-style",
        "1.5:expect:state:look==cartoon",
        "1.5:expect:ui:text:Cartoon",
        "1.5:screenshot:cartoon.png",
        "1.7:look:ink-comic",
        "1.9:expect:state:look==ink-comic",
        "1.9:screenshot:ink-comic.png",
        "2.1:look:watercolor",
        "2.3:expect:state:look==watercolor",
        "2.3:screenshot:watercolor.png",
        "2.5:ui:activate:#blade",
        "2.6:expect:state:equipped==0",
        "2.6:expect:state:attackPower==10",
        "2.6:expect:ui:text:Attack 10",
        "2.7:ui:activate:#beam",
        "2.8:expect:state:beamOn==0",
        "2.9:show:paused",
        "3.2:expect:ui:text:Attack 10",
        "3.3:ui:activate:#resume",
        "3.5:expect:state:screen==playing",
        "3.5:expect:state:clothMotion>0.05",
        "3.5:expect:state:softCenterY<0.6",
        "3.55:ui:activate:#blade",
        "3.65:equip:on",
        "3.7:expect:state:equipped==1",
        "3.7:expect:state:attackPower==25",
        "3.7:expect:ui:text:Attack 25",
        "3.8:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "deterministic replay hash").toBe(run.hashes[1]);
    const dash = (file: string) => run.json<{ elements: { id: string; disabled: boolean }[] }>(file).elements.find(e => e.id === "dash");
    expect(dash("cooling.json")?.disabled).toBe(true);
    expect(dash("ready.json")?.disabled).toBe(false);
    const heard = run.wav("shrine.wav");
    expect(heard.rms, "shrine koto/shamisen music plays").toBeGreaterThan(0.005);
    expect(heard.peak, "audio does not clip").toBeLessThan(1);
    run.frame("anime.png", () => {
      const drawn = run.json<Drawn>("anime.json").entities;
      expect(drawn.find((e) => e.id === "heroine")?.reason, "heroine drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "torii-gate")?.reason, "torii drawn").toBe("drawn");
    });
  });
});
