# The art contract

A project without a look renders realistically with no asset constraints. A
checked `file.look` adds render resources and an asset contract for the scene;
the UI pack is project.ts's separate `ui` ([UI](ui.md) §3.2). Genre never picks
a style. [`art.rs`](../crates/og-api/api/art.rs) owns fields and defaults; a
zero constraint imposes none.

## 2. Art pipeline

### 2.1 Art resources

`ArtPalette`, `ArtPixels`, `ArtTexels`, `ArtShape`, `ArtLine`, `ArtMotion` and
`ArtCamera`. Presets live in `templates/looks/`; a game's look extends one.

### 2.2 Briefs and platform boundary

[`brief.ts`](../packages/knowledge/scripts/brief.ts) exports `artBrief` (look,
references and subject to an asset request), `presetLook` (an embedded preset)
and `readLook` (the cook's `.og/cook/look.json`); see
[knowledge](../packages/knowledge/README.md). The platform or author generates
assets; the engine never calls a model or overwrites accepted source art.

### 2.3 Conformance

The cook conforms imported textures, models and animation deterministically
without changing raw sources. `conform: { kind: "off" }` opts an import out.
Character and effect roles pick their geometry treatment; `file.vfx2d` sheets
bypass sprite conformance.

### 2.4 Runtime treatment

Sprite outlines, palette swaps, pixel-art rotation and camera defaults apply at
runtime; frame grading belongs to the look.

### 2.5 Checking

`og inspect art` reports measurements against the contract and judges nothing.

### 2.6 Catalogue and previews

[`looks/catalogue.json`](../packages/knowledge/looks/catalogue.json) owns
creation copy, views, checks and asset specs. Its five looks and the UI pack
`og create` pairs with each: low-poly (candy), cartoon, anime, pixel, neon.
Previews are engine frames; [`templates/looks/preview/`](../templates/looks/preview/README.md)
captures them.

### 2.7 Authored sources

`og brief materials <library.ts> --json` lists material requests;
`og bake materials` prepares the accepted images.

### 2.8 Auto-rig input

Auto-rigging reads layered images declared with `file.rig2d`
(`og api show file:rig2d`).

### 2.9 Audio briefs

`audioBrief` turns creation choices into music and sound requests.

### 2.10 Mood

A look's mood is one of og-bundle's `MOODS`: `bright`, `dark`, `warm`, `cold`,
`soft`, `high-contrast`. A game mood other than the preset's applies its layer
before game overrides; layers change grading, lighting and palette only.

### 2.11 Views

Side-view, top-down and 3D are drawing choices; there are no look variants.

## 3. Effect packs

[`scripts/vfx-pack.ts`](../scripts/vfx-pack.ts) and the
[installer](../packages/engine/src/node/vfx-pack.ts) own validation. A pack
holds `extension.json` (`kind: "vfx"`), checked declarations in `content/`,
raw assets and licences; `assets.json` records engine identity, file hashes,
provenance and licences. `preview/` is never shipped.

`og add vfx <directory-or-name> --project <root>` installs into
`content/vfx/<name>/` and `assets/vfx/<name>/`, refusing an existing root,
bad metadata, an unsupported `minEngine` (`--any-engine` skips it) or unsafe
paths, and rolling back on failure. Effects load as `base/vfx/<name>/<stem>`.

```sh
bun scripts/vfx-pack.ts manifest <pack> --spec <spec.json>
bun scripts/vfx-pack.ts preview <pack>
og preview vfx base/fx/hit
```

The script takes GPU locks itself; do not wrap it. Review sheets on a real GPU
([CI](ci.md#the-gpu-host)).

Bundled packs live in `packages/engine/extensions/` (`og api list --kind vfx`).
Downloadable packs live in [`packages/vfx-packs/`](../packages/vfx-packs/)
and are listed in a [release](release.md)'s `manifest.json.vfx`. The installer
verifies the minisign-signed checksums and archive digests and checks
extraction paths, entry kinds and limits, never following links.
`ORIGIN_ENGINE_DOWNLOADS` selects the channel; `ORIGIN_ENGINE_PUBKEY` a test key.
