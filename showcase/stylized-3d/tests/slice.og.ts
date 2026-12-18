// Full Sakura Shrine vertical slice at 1280x720: title vista -> courtyard
// approach -> dash & Spirit Slash to cleanse West Chozuya lantern -> Spirit
// Beam to cleanse East Ema lantern -> real KeyW climb up the stone staircase
// through the crimson Torii -> cleanse Upper Sanctum lantern to unseal the
// Honden -> enter the sanctum -> restart cleanly via #again.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn {
  entities: { id: string; reason: string }[];
}

describe("Sakura Shrine vertical slice", () => {
  test("title, tiered approach, dash, slash, beam, stair climb, unsealed Honden, and restart", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "1280x720",
      budget: budget("prepass", "main", "overlay"),
      invariants: [
        "entity:heroine:og.Transform.position.y>-0.5",
        "state:cleansed<=3",
      ],
      require: [
        "heroine dashes",
        "heroine slashes",
        "spirit beam toggled",
        "lantern cleansed",
        "honden seal opened",
        "sanctum entered",
      ],
      commands: [
        // 1. Title screen over sunlit shrine approach -> Enter Shrine.
        "0.15:screenshot:title.png",
        "0.20:ui:activate:#enter-shrine",
        "0.55:expect:state:screen==playing",
        "0.55:expect:state:cleansed==0",
        "0.55:dump_drawn:approach.json",
        "0.55:screenshot:approach.png",

        // 2. Dash and slash to cleanse Lantern 0 (West / Chozuya at -3.4, 1.8).
        "0.70:key_down:KeyW",
        "0.70:key_down:KeyA",
        "0.75:dash",
        "0.95:expect:state:dashing==1",
        "0.95:screenshot:dash.png",
        "1.35:key_up:KeyW",
        "1.35:key_up:KeyA",
        "1.45:slash",
        "1.85:expect:state:cleansed==1",

        // 3. Cross to Lantern 1 (East / Ema at +3.4, 1.8) and channel Spirit Beam.
        "1.90:key_down:KeyD",
        "2.45:key_up:KeyD",
        "2.50:beam:on",
        "2.68:expect:state:beamOn==1",
        "2.68:screenshot:beam.png",
        "2.80:get:spirit-beam:incoming.json",
        "2.85:get:seal-tether-1:outgoing.json",
        "3.15:expect:state:cleansed==2",
        "3.15:expect:state:beamOn==0",
        "3.15:expect:entity:spirit-beam:og.Beam.opacity==0",
        "3.15:expect:entity:seal-tether-1:og.Beam.opacity>0",
        "3.20:beam:off",

        // 4. Center at foot of Torii and climb the grand stone staircase with real KeyW.
        "3.30:teleport:heroine:0,0.06,-3.8",
        "3.30:set:heroine.og.OrbitCamera.azimuth=0.0",
        "3.40:key_down:KeyW",
        "5.25:key_up:KeyW",
        "5.30:expect:state:heroY>1.8",
        "5.35:key_down:KeyA",
        "5.75:key_up:KeyA",
        "5.80:slash",
        "6.25:expect:state:cleansed==3",
        "6.25:expect:state:hondenOpen==1",
        "6.35:dump_drawn:unsealed.json",
        "6.35:screenshot:unsealed.png",

        // 5. Enter the unsealed Honden veranda -> Cleared card -> Play Again (#again).
        "6.45:key_down:KeyW",
        "6.45:key_down:KeyD",
        "7.45:key_up:KeyD",
        "7.85:key_up:KeyW",
        "8.10:expect:state:screen==cleared",
        "8.10:expect:state:cleared==1",
        "8.10:screenshot:cleared.png",

        "8.25:ui:activate:#again",
        "8.60:expect:state:screen==playing",
        "8.60:expect:state:cleansed==0",
        "8.60:expect:state:hondenOpen==0",
        "8.60:expect:state:equipped==1",
        "8.65:quit",
      ].join(";"),
    });

    expect(run.quit, "slice reached quit").toBe(true);
    expect(run.hashes[0], "deterministic replay hash").toBe(run.hashes[1]);
    const incoming = run.json<{ value: { components: { "og.Beam": { end: number[] } } } }>("incoming.json");
    const outgoing = run.json<{ value: { components: { "og.Transform": { position: number[] } } } }>("outgoing.json");
    expect(incoming.value.components["og.Beam"].end, "light changes hands at the lantern crown")
      .toEqual(outgoing.value.components["og.Transform"].position);
    const shots = ["title.png", "approach.png", "dash.png", "beam.png", "unsealed.png", "cleared.png"];
    run.frame(shots, () => {
      for (const file of shots) {
        const { width, height } = run.pixels(file);
        expect(width).toBe(1280);
        expect(height).toBe(720);
      }
      const approach = run.json<Drawn>("approach.json").entities;
      for (const id of ["heroine", "torii-gate", "honden", "chozuya", "ema-rack", "mountain-peak-0"]) {
        expect(approach.find((e) => e.id === id)?.reason, `${id} drawn in approach`).toBe("drawn");
      }
      const unsealed = run.json<Drawn>("unsealed.json").entities;
      for (const id of ["heroine", "spirit-blade", "honden"]) {
        expect(unsealed.find((e) => e.id === id)?.reason, `${id} drawn in unsealed`).toBe("drawn");
      }
    });
  }, 180_000);
});
