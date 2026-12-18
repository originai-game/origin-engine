// Aegis Outpost 1280x720 vertical slice: deploy squad, rally into wedge behind
// arctic cover, engage & neutralize 3 hostile recon drones with tracer fire,
// inspect eye-level aurora combat view, activate the radar relay beacon, clear
// the sector, and verify clean mission reset on Redeploy.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn {
  entities: { id: string; reason: string }[];
}

describe("aegis outpost vertical slice", () => {
  test("deploy, rally, neutralize hostile drones, activate relay beacon, clear sector, and redeploy", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "1280x720",
      budget: budget("prepass", "main", "overlay"),
      require: [
        "crowd squad navigates outpost",
        "squad crowd rallied",
        "tactical camera switched",
        "hostile drone neutralized",
        "all hostiles neutralized",
        "relay beacon activated",
        "outpost sector secured",
      ],
      commands: [
        "0.1:ui:activate:#deploy-squad",
        "0.8:expect:state:screen==playing",
        "0.8:expect:state:dronesLeft==3",
        "0.8:dump_drawn:overwatch.json",
        "0.8:screenshot:overwatch.png",
        "1.0:ui:activate:#rally",
        "1.2:expect:state:formation==wedge",
        "1.2:ui:activate:#engage",
        "1.24:expect:state:shotsFired==0",
        "1.3:screenshot:crossfire.png",
        "1.35:expect:state:shotsFired==1",
        "1.48:expect:entity:squad-tracer:og.Beam.opacity==0",
        "1.7:expect:state:engaged==1",
        "1.7:expect:state:intercepted==1",
        "1.7:expect:state:suppressedUnit==0",
        "1.7:expect:entity:commando-0/RightHand:og.IkChain.error<0.001",
        "1.7:expect:entity:commando-0/LeftHand:og.IkChain.error<0.001",
        "1.7:screenshot:firefight.png",
        "2.1:ui:activate:#switch-view",
        "2.1:expect:state:suppressedUnit>0",
        "2.7:expect:state:cameraMode==fps",
        "2.7:screenshot:fps-combat.png",
        "4.2:expect:state:dronesLeft==0",
        "4.2:expect:state:shotsFired==9",
        "4.2:expect:state:phase==beacon",
        "4.3:ui:activate:#switch-view",
        "4.9:expect:state:cameraMode==pan",
        "4.9:ui:activate:#beacon",
        "5.5:expect:state:phase==charging",
        "5.5:screenshot:beacon.png",
        "6.8:expect:state:screen==cleared",
        "6.8:expect:state:phase==cleared",
        "6.8:screenshot:cleared.png",
        "7.0:ui:activate:#again",
        "7.3:expect:state:screen==playing",
        "7.3:expect:state:phase==contact",
        "7.3:expect:state:dronesLeft==3",
        "7.3:expect:state:intercepted==0",
        "7.3:expect:state:shotsFired==0",
        "7.4:quit",
      ].join(";"),
    });
    expect(run.hashes[0], "deterministic replay hash").toBe(run.hashes[1]);
    run.frame(["overwatch.png", "crossfire.png", "firefight.png", "fps-combat.png", "beacon.png", "cleared.png"], () => {
      const drawn = run.json<Drawn>("overwatch.json").entities;
      for (const id of ["command-bunker", "commando-0", "arctic-rover", "radar-tower", "optic-mirror", "arctic-river"]) {
        expect(drawn.find((e) => e.id === id)?.reason, id).toBe("drawn");
      }
      expect(run.pixels("overwatch.png").width).toBe(1280);
    });
  }, 180_000);
});
