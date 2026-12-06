// Cargo's og-build-id build hook calls this with the checkout root. No Git,
// timestamps or paths enter the identity, so native and wasm builds agree.
import { createHash } from "node:crypto";
import { readdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, relative, resolve } from "node:path";

const root = process.argv[2]!;
// og-generation and og-worldgen are shared: content runs og.procgen while it
// cooks (generator.rs), as terrains, districts and scatters do.
const shared = ["Cargo.lock", "Cargo.toml", "crates/og-core", "crates/og-core-derive", "crates/og-blob", "crates/og-bundle", "crates/og-render-data", "crates/og-cook/src/cook/mod.rs", "crates/og-cook/src/cook/pipeline", "crates/og-cook/src/cook/generator", "crates/og-cook/src/cook/generator_value.js", "crates/og-generation", "crates/og-worldgen", "crates/og-cook/src/cook/source_schemas", "third_party/glamx", "third_party/nsh-jsx", "packages/engine/src/author.js", "packages/engine/src/schema.ts", "packages/engine/src/records.ts", "packages/engine/src/server-schema.ts", "scripts/build-identity.ts"];
const areas: Record<string, string[]> = {
  blob: shared,
  texture: ["crates/og-cook/src/cook/formats/texture", "crates/og-cook/src/cook/formats/ktx2_source.rs", "crates/og-cook/src/cook/formats/texture_array.rs", "crates/og-cook/src/cook/conform/texture2d", "crates/og-cook/src/cook/conform/mesh.rs", "third_party/basis-universal", "third_party/basis-universal-sys"],
  model: ["crates/og-shape", "crates/og-cook/src/cook/formats/model", "crates/og-cook/src/cook/conform/mesh"],
  anim: ["crates/og-anim", "crates/og-cook/src/cook/formats/anim", "crates/og-cook/src/cook/systems/rig2d.rs"],
  fracture: ["crates/og-physics-data", "crates/og-cook/src/cook/systems/fracture"],
  audio: ["crates/og-audio/src/synth", "crates/og-cook/src/cook/formats/audio.rs", "crates/og-cook/src/cook/formats/sfx"],
  font: ["crates/og-text", "crates/og-draw", "crates/og-ui-next", "crates/og-cook/src/cook/formats/font", "crates/og-cook/src/cook/formats/icons.rs", "third_party/fdsm", "third_party/font-rs", "third_party/parley", "third_party/parley_engine", "third_party/taffy", "third_party/tiny-skia"],
  video: ["crates/og-cook/src/cook/formats/video", "crates/og-cook/src/cook/systems/flipbook"],
  scene: ["crates/og-cook/src/cook/formats/scene", "crates/og-cook/src/cook/formats/timeline.rs"],
  data: ["crates/og-story", "crates/og-tilemap", "crates/og-cook/src/cook/systems/table", "crates/og-cook/src/cook/systems/strings.rs", "crates/og-cook/src/cook/systems/story.rs", "crates/og-cook/src/cook/systems/tilemap.rs", "crates/og-cook/src/cook/systems/behaviour.rs"],
  nav: ["crates/og-ai", "crates/og-cook/src/cook/systems/navmesh.rs"],
  look: ["crates/og-cook/src/cook/systems/look", "templates/looks"],
  shader: ["crates/og-cook/src/cook/systems/shader_check.rs"],
  ui: ["crates/og-ui-model", "crates/og-ui-next", "crates/og-cook/src/cook/ui_packs.rs", "crates/og-cook/src/cook/ui_layouts.rs"],
  effect: ["crates/og-cook/src/cook/systems/effect", "crates/og-cook/src/cook/systems/vfx2d", "crates/og-cook/src/cook/systems/flipbook"],
  lighting: ["crates/og-bake", "crates/og-cook/src/cook/systems/environment.rs"],
  terrain: ["crates/og-cook/src/cook/systems/terrain"],
  hlod: ["crates/og-cook/src/cook/systems/hlod"],
};

const EXCLUDED_ENGINE_FILES = new Set([
  "packages/engine/src/build-identity.ts",
  "packages/engine/src/node/gallery.ts",
  "packages/engine/src/node/probe-capture.ts",
  "packages/engine/src/node/ui-run.ts",
  "packages/engine/src/node/ui-check.ts",
]);

function walk(dir: string): string[] {
  return readdirSync(join(root, dir), { withFileTypes: true }).flatMap(entry => {
    if (["target", "node_modules", ".git", ".og", "cooked", "og-out", "installs", "references"].includes(entry.name) || entry.isSymbolicLink()) return [];
    if (dir === "crates" && ["og-tests", "og-tests-web"].includes(entry.name)) return [];
    if (dir === "packages/engine/src/node" && ["gallery-sheets", "ui-check"].includes(entry.name)) return [];
    const path = `${dir}/${entry.name}`;
    if (entry.isDirectory()) return walk(path);
    return /\.(rs|toml|lock|wgsl|ts|tsx|js|json|c|h|cpp|hpp|cxx|inc|inl|css|glsl|html)$/.test(path) && !path.endsWith("og-assets.json") && !EXCLUDED_ENGINE_FILES.has(path) ? [path] : [];
  });
}
const sources = ["Cargo.lock", "Cargo.toml", "rust-toolchain.toml", "scripts/build-identity.ts", ...walk("crates"), ...walk("third_party"), ...walk("packages/engine/src"), ...walk("packages/engine/shell")];
// Hash static includes with the source that embeds them, including binary
// tables and look inputs outside crates, never adjacent author work.
const embedded = sources.filter(path => path.startsWith("crates/") && path.endsWith(".rs")).flatMap(owner =>
  [...readFileSync(join(root, owner), "utf8").matchAll(/include_(?:str|bytes)!\(\s*"([^"]+)"\s*\)/g)]
    .map(match => ({ owner, path: relative(root, resolve(root, dirname(owner), match[1]!)).replaceAll("\\", "/") })));
const files = [...new Set([...sources, ...embedded.map(input => input.path)])].sort();
// Directory watches detect added and removed source files, not just edits.
console.log(`cargo:rerun-if-changed=${root}/crates`);
console.log(`cargo:rerun-if-changed=${root}/third_party`);
console.log(`cargo:rerun-if-changed=${root}/templates/looks`);
console.log(`cargo:rerun-if-changed=${root}/packages/engine/src`);
console.log(`cargo:rerun-if-changed=${root}/packages/engine/shell`);
console.log(`cargo:rerun-if-changed=${root}/rust-toolchain.toml`);
console.log(`cargo:rerun-if-changed=${root}/Cargo.lock`);
console.log(`cargo:rerun-if-changed=${root}/Cargo.toml`);
console.log(`cargo:rerun-if-changed=${root}/scripts/build-identity.ts`);
for (const input of embedded) console.log(`cargo:rerun-if-changed=${root}/${input.path}`);
const digest = (paths: string[]) => {
  const hash = createHash("sha256");
  for (const path of paths) {
    const bytes = readFileSync(join(root, path));
    hash.update(path).update("\0").update(String(bytes.length)).update("\0").update(bytes);
  }
  return hash.digest("hex");
};
const identity = digest(files);
console.log(`cargo:rustc-env=OG_BUILD_ID=${identity}`);
const module = join(root, "packages/engine/src/build-identity.ts");
const source = `// Generated by scripts/build-identity.ts during Cargo builds.\nexport const ENGINE_BUILD = ${JSON.stringify(identity)};\n`;
let previous = "";
try { previous = readFileSync(module, "utf8"); } catch {}
if (previous !== source) writeFileSync(module, source);
const matches = (path: string, input: string) => path === input || path.startsWith(`${input}/`) || path === `${input}.rs`;
// A new cook implementation is shared until an area explicitly owns it: no
// forgotten number or source-file registration can leave stale cache entries.
const owned = Object.values(areas).flat();
const commonCook = files.filter(path => path.startsWith("crates/og-cook/src/") && !owned.some(input => matches(path, input)));
for (const [area, inputs] of Object.entries(areas)) {
  const paths = new Set(files.filter(path => commonCook.includes(path)
    || path.startsWith("crates/og-shape-formats/")
    || [...shared, ...inputs].some(input => matches(path, input))));
  for (const input of embedded) if (paths.has(input.owner)) paths.add(input.path);
  console.log(`cargo:rustc-env=OG_BUILD_${area.toUpperCase()}=${digest([...paths].sort()).slice(0, 16)}`);
}
