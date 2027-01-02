// bun scripts/anim-pack.ts packages/anim-packs/quaternius-ual
// Verify checked-in adaptations or extract catalogued GLBs from pinned CC0 ZIPs.
// Release assembly calls this on a git archive, never on the working tree.
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

interface Library {
  url?: string;
  sha256: string;
  variants: Record<string, string>;
  categories: Record<string, string[]>;
  /** Clips of the file the catalogue leaves out: the everyday pack stands, walks, runs, climbs and gets up. */
  omitted?: string[];
}

export function prepareAnimations(pack: string): void {
  const { libraries }: { libraries: Record<string, Library> } = JSON.parse(readFileSync(join(pack, "assets.json"), "utf8"));
  const temp = mkdtempSync(join(tmpdir(), "og-anim-"));
  const zip = join(temp, "source.zip");
  try {
    for (const library of Object.values(libraries)) {
      const verify = (bytes: Buffer, source: string) => {
        if (createHash("sha256").update(bytes).digest("hex") !== library.sha256) throw new Error(`${source}: SHA256 mismatch`);
      };
      const extract = (member: string) => execFileSync("unzip", ["-p", zip, `*/${member}`], { maxBuffer: 32 << 20 });
      if (library.url) {
        execFileSync("curl", ["-fsSL", "--retry", "3", "-o", zip, library.url]);
        verify(readFileSync(zip), library.url);
        if (!extract("License.txt").includes("CC0 1.0 Universal")) throw new Error(`${library.url}: missing CC0 licence`);
      } else if (!readFileSync(join(pack, "NOTICE"), "utf8").trim()) {
        throw new Error(`${pack}: missing attribution`);
      }
      const expected = [...Object.values(library.categories).flat(), ...library.omitted ?? []].sort();
      for (const file of Object.values(library.variants)) {
        const glb = library.url ? extract(`Unreal-Godot/${file}`) : readFileSync(join(pack, file));
        if (!library.url) verify(glb, file);
        const doc = JSON.parse(glb.toString("utf8", 20, 20 + glb.readUInt32LE(12)));
        const names = doc.animations.map((clip: { name: string }) => clip.name).sort();
        if (JSON.stringify(names) !== JSON.stringify(expected)) throw new Error(`${file}: clip catalogue differs from GLB`);
        if (library.url) writeFileSync(join(pack, file), glb);
      }
    }
  } finally {
    rmSync(temp, { recursive: true, force: true });
  }
}

if (import.meta.main) prepareAnimations(process.argv[2]!);
