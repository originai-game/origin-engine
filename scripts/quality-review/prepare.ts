// Reuse the repository's pinned showcase art, never regenerate or duplicate it in git.
import { copyFile, mkdir } from "node:fs/promises";
import { dirname, resolve } from "node:path";

const source = resolve(import.meta.dir, "../../showcase/the-last-light/assets");
for (const path of ["models/cottage.glb", "models/boulder.glb", "terrain/textures/forest_ground_04_diff_1k.jpg"]) {
  const target = resolve(import.meta.dir, "assets", path);
  await mkdir(dirname(target), { recursive: true });
  await copyFile(resolve(source, path), target);
}
