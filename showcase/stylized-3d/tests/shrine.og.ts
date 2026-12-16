import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Drawn {
  entities: { id: string; reason: string }[];
}

describe("sakura shrine stylized 3D showcase", () => {
  test("touch pauses through the screen stack and keyboard play hides the touch button", async () => {
    const run = await runPlaytest({
      size: "844x390",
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

  test("live NPR look switching, equipment, beam toggle, and audio", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "1280x720",
      require: [
        "stylized look switched",
        "spirit blade toggled",
        "spirit beam toggled",
      ],
      commands: [
        "0.1:ui:activate:#enter-shrine",
        "0.5:expect:state:screen==playing",
        "0.5:expect:ui:text:Anime",
        "0.5:expect:state:look==anime",
        "0.5:expect:state:equipped==1",
        "0.5:expect:state:attackPower==25",
        "0.5:dump_drawn:anime.json",
        "0.5:listen:shrine.wav:1",
        "0.5:screenshot:anime.png",
        "0.9:ui:activate:#cycle-style",
        "1.15:expect:state:look==cartoon",
        "1.15:expect:ui:text:Cartoon",
        "1.15:screenshot:cartoon.png",
        "1.35:look:ink-comic",
        "1.6:expect:state:look==ink-comic",
        "1.6:screenshot:ink-comic.png",
        "1.8:look:watercolor",
        "2.05:expect:state:look==watercolor",
        "2.05:screenshot:watercolor.png",
        "2.25:ui:activate:#blade",
        "2.4:expect:state:equipped==0",
        "2.4:expect:state:attackPower==10",
        "2.4:expect:ui:text:Attack 10",
        "2.5:beam:on",
        "2.65:expect:state:beamOn==1",
        "2.75:beam:off",
        "2.9:expect:state:beamOn==0",
        "3.0:show:paused",
        "3.25:expect:ui:text:Attack 10",
        "3.35:ui:activate:#resume",
        "3.55:expect:state:screen==playing",
        "3.6:equip:on",
        "3.75:expect:state:equipped==1",
        "3.75:expect:state:attackPower==25",
        "3.75:expect:ui:text:Attack 25",
        "3.85:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "deterministic replay hash").toBe(run.hashes[1]);
    const heard = run.wav("shrine.wav");
    expect(heard.rms, "shrine koto/shamisen music plays").toBeGreaterThan(0.005);
    expect(heard.peak, "audio does not clip").toBeLessThan(1);
    run.frame(["anime.png", "cartoon.png", "ink-comic.png", "watercolor.png"], () => {
      const drawn = run.json<Drawn>("anime.json").entities;
      expect(drawn.find((e) => e.id === "heroine")?.reason, "heroine drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "torii-gate")?.reason, "torii drawn").toBe("drawn");
    });
  });
});
