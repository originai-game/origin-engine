import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn {
  entities: { id: string; reason: string }[];
}

describe("aegis outpost tactical 3D showcase", () => {
  test("8-unit crowd navigation, PanCamera to FirstPersonCamera switch, aurora, river, mirror, fluid3d, lines/points and audio", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "960x540",
      budget: budget("prepass", "main", "overlay"),
      require: [
        "tactical camera switched",
        "squad crowd rallied",
        "coolant force field toggled",
        "crowd squad navigates outpost",
        "3D coolant fluid active",
      ],
      commands: [
        "0.1:show:playing",
        "0.6:expect:state:cameraMode==pan",
        "0.6:dump_drawn:pan.json",
        "0.6:listen:outpost.wav:1",
        "0.6:screenshot:pan.png",
        "0.9:rally:wedge",
        "1.2:expect:state:formation==wedge",
        "1.2:expect:state:rallyCount==1",
        "1.4:cam:fps",
        "1.9:expect:state:cameraMode==fps",
        "1.9:screenshot:fps.png",
        "2.1:vortex:off",
        "2.2:expect:state:vortexOn==0",
        "2.3:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "deterministic replay hash").toBe(run.hashes[1]);
    const heard = run.wav("outpost.wav");
    expect(heard.rms, "arctic outpost ambient audio plays").toBeGreaterThan(0.003);
    expect(heard.peak, "audio does not clip").toBeLessThan(1);
    run.frame("pan.png", () => {
      const drawn = run.json<Drawn>("pan.json").entities;
      expect(drawn.find((e) => e.id === "command-bunker")?.reason, "bunker drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "commando-0")?.reason, "commando 0 drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "optic-mirror")?.reason, "mirror drawn").toBe("drawn");
    });
  });
});
