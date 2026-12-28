// The one classic script a store package's game is (src/hermes/package.ts),
// for a game with a TSX interface that uses a built-in component: what Hermes
// is given compiles without modules and shows the interface.
import { expect, test } from "bun:test";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";
import { bundle } from "../src/hermes/package.ts";

const GAME = `import { og } from "@origingame/engine";
import { Text, View, mount } from "@origingame/engine/ui";
import { MenuEntry, MenuList } from "@origingame/engine/ui/controls";
export default og.game({
  tick: 60, seed: 1,
  start() { og.assert.always(true, "it starts"); },
  ui: (world) => mount(world, () => (
    <View class="p-4">
      <Text>Packed title</Text>
      <MenuList label="Menu"><MenuEntry id="start" label="Set out" onPress={() => {}} /></MenuList>
    </View>
  )),
});
`;
const src = (file: string) => JSON.stringify(fileURLToPath(new URL(`../src/${file}`, import.meta.url)));

/** In the shell's place: the game on this machine's host, which the runner leaves in `__binding`. */
const DRIVER = `import { bindHost, createEngine } from ${src("runtime.ts")};
export function main(game) {
  bindHost(globalThis.__binding);
  const made = createEngine(game, {});
  if (!made.ok) throw new Error(made.reason);
  for (let i = 0; i < 5; i++) { const r = made.value.frame(1000 / 60); if (!r.ok) throw new Error(r.reason); }
  console.log(JSON.stringify(made.value.probe.dump({ what: "ui" })));
  made.value.destroy();
}
`;
/** A process of its own: the script holds a second copy of the runtime. */
const RUNNER = `import { readFileSync } from "node:fs";
import { loadNativeHost } from ${src("node/index.ts")};
globalThis.__binding = loadNativeHost();
new Function(readFileSync(process.argv[2], "utf8"))();
`;

test("a game with a TSX interface packs into one script that shows it", async () => {
  const dir = mkdtempSync(join(tmpdir(), "og-hermes-package-"));
  try {
    writeFileSync(join(dir, "main.tsx"), GAME);
    writeFileSync(join(dir, "driver.ts"), DRIVER);
    writeFileSync(join(dir, "runner.ts"), RUNNER);
    const out = join(dir, "game.js");
    await bundle(join(dir, "main.tsx"), join(dir, "driver.ts"), "hermes", out);
    expect(readFileSync(out, "utf8")).not.toContain("import.meta");
    const run = spawnSync(process.execPath, [join(dir, "runner.ts"), out], { encoding: "utf8", env: { ...process.env, OG_RENDERER: "none" } });
    expect(run.stderr).not.toContain("rror:");
    expect(run.stdout).toContain("Packed title");
    expect(run.stdout).toContain("Set out");
  } finally {
    rmSync(dir, { recursive: true, force: true });
  }
}, 60_000);
