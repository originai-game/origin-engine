import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Drawn {
  entities: { id: string; reason: string }[];
}

describe("aegis outpost tactical 3D showcase", () => {
  test("8-unit crowd navigation, PanCamera to FirstPersonCamera switch, aurora, river, mirror, fluid3d, lines/points and audio", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "960x540",
      require: [
        "tactical camera switched",
        "squad crowd rallied",
        "coolant force field toggled",
        "crowd squad navigates outpost",
        "3D coolant fluid active",
      ],
      commands: [
        "0.1:ui:activate:#deploy-squad",
        "0.45:expect:state:crowdRunning==2",
        "0.6:expect:state:screen==playing",
        "0.6:expect:state:cameraMode==pan",
        "0.6:expect:state:fluidCount==140",
        "0.6:dump_drawn:pan.json",
        "0.6:listen:outpost.wav:1",
        "0.6:screenshot:pan.png",
        "0.62:touch_move_to:unit-2",
        "0.65:touch_start",
        "0.7:touch_end",
        "0.8:expect:state:pointUnit==2",
        "0.85:expect:state:crowdRunning==0",
        "0.9:ui:activate:#rally",
        "1.2:expect:state:formation==wedge",
        "1.2:expect:state:crowdRunning==2",
        "1.2:expect:state:rallyCount==1",
        "1.2:expect:ui:text:Perimeter",
        "1.4:ui:activate:#switch-view",
        "1.55:dump_entity:commando-0/RightFoot:foot.json",
        "1.6:expect:state:cameraBlend>0",
        "1.6:expect:state:cameraBlend<1",
        "1.6:expect:ui:text:Switching…",
        "1.9:expect:state:cameraMode==fps",
        "1.9:expect:state:cameraBlend==1",
        "1.9:expect:ui:text:View linked",
        "1.9:screenshot:fps.png",
        "2.1:ui:activate:#coolant",
        "2.2:expect:state:vortexOn==0",
        "2.3:ui:activate:#unit-2",
        "2.4:expect:state:pointUnit==0",
        "2.5:show:paused",
        "2.8:ui:activate:#resume",
        "3.0:expect:state:screen==playing",
        "3.0:expect:state:formation==wedge",
        "3.1:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "deterministic replay hash").toBe(run.hashes[1]);
    // The parade ground is stationary with an identity transform. Moving
    // the agent after IK used to offset the drawn pivot by a full step.
    const { footContact } = run.json<{ render: { footContact: {
      pivot: "heel" | "ball"; anchor: number[]; drawnWorld: Record<"heel" | "ball", number[]>;
    } } }>("foot.json").render;
    expect(footContact.pivot).toBeTruthy();
    const point = footContact.drawnWorld[footContact.pivot];
    expect(Math.hypot(point[0]! - footContact.anchor[0]!, point[2]! - footContact.anchor[2]!)).toBeLessThan(0.001);
    const heard = run.wav("outpost.wav");
    expect(heard.rms, "arctic outpost ambient audio plays").toBeGreaterThan(0.003);
    expect(heard.peak, "audio does not clip").toBeLessThan(1);
    run.frame("pan.png", () => {
      const drawn = run.json<Drawn>("pan.json").entities;
      expect(drawn.find((e) => e.id === "command-bunker")?.reason, "bunker drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "commando-0")?.reason, "commando 0 drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "optic-mirror")?.reason, "mirror drawn").toBe("drawn");
      expect(drawn.find((e) => e.id === "arctic-river")?.reason, "river drawn").toBe("drawn");
    });
  });
});
