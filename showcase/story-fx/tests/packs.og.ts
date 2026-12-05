import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { VOLUMES } from "../lib/volumes.ts";

const EXHIBITS = VOLUMES.reduce((n, v) => n + v.exhibits.length, 0);

// Every VFX pack, bundled and downloadable, Effekseer and the engine's own,
// 3D and layered 2D: each exhibit loads and spawns, and the gallery puts
// every volume's first spell on the dais.
test("every VFX pack's exhibits load and spawn", async () => {
  const commands = ["0:shell_show:playing", "0:sfx_play:archive", "0:sfx_hold"];
  commands.push("1.0:sfx_survey", `1.2:expect:state:surveyed==${EXHIBITS}`, `1.2:expect:state:survey_packs==${VOLUMES.length}`, "1.2:expect:state:survey_failed==0");
  VOLUMES.forEach((_, i) => {
    const at = 1.5 + i * 0.5;
    commands.push(`${at.toFixed(1)}:sfx_volume:${i}`, `${(at + 0.2).toFixed(1)}:expect:state:volume==${i}`, `${(at + 0.2).toFixed(1)}:expect:state:effect_live==1`);
  });
  // One 2D volume straight to another: the stage behind the spell is replaced.
  const layered = VOLUMES.flatMap((v, i) => (v.layered ? [i] : []));
  const flip = 1.5 + VOLUMES.length * 0.5;
  commands.push(`${flip.toFixed(1)}:sfx_volume:${layered[0]}`, `${(flip + 0.3).toFixed(1)}:sfx_volume:${layered[1]}`, `${(flip + 0.5).toFixed(1)}:expect:state:effect_live==1`);
  const end = flip + 0.6;
  commands.push(`${end.toFixed(1)}:expect:state:refused==0`, `${end.toFixed(1)}:expect:state:volumes_shown==${VOLUMES.length}`, `${(end + 0.1).toFixed(1)}:quit`);
  const run = await runPlaytest({ commands: commands.join(";") });
  expect(run.quit).toBe(true);
}, 180_000);

// The gallery turns its own pages: after one exhibit's time the next is on the dais.
test("the Archive turns its pages", async () => {
  const run = await runPlaytest({
    commands: [
      "0:shell_show:playing",
      "0:sfx_play:archive",
      "1.0:expect:state:volume==0",
      "1.0:expect:state:exhibit==0",
      "6.5:expect:state:exhibit==1",
      "6.5:expect:state:effect_live==1",
      "6.6:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 180_000);
