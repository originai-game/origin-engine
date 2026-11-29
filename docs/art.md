# The art contract

A project without a look uses the engine's realistic rendering, with no
stylised asset constraints. Genre does not select a style. A checked
`file.look` declaration adds render resources and an asset contract; it is the
scene alone. The UI's pack and seed colours are og-project.json's own `ui`
(absent, the default pack), independent of the look: neither implies the
other ([UI](ui.md) §3.2). The IDL's [`art.rs`](../crates/og-api/api/art.rs) owns
fields and defaults; a zero constraint imposes none.

## 2. Art pipeline

### 2.1 Art resources

The seven resources are `ArtPalette`, `ArtPixels`, `ArtTexels`, `ArtShape`,
`ArtLine`, `ArtMotion` and `ArtCamera`: palette, pixel grid, texel density,
geometry, outlines, animation sampling and camera defaults. Presets live under
`templates/looks/`; game looks extend and override them. `og-project.json`
names the optional look as a preset or canonical content reference, and the
optional `ui` beside it.

### 2.2 Briefs and platform boundary

[`brief.ts`](../packages/knowledge/scripts/brief.ts) exports `artBrief`,
`readLook` and `presetLook` through the create package. `artBrief` compiles the
accepted look, catalogue direction, references and subject into an asset
request. `presetLook` reads a checked embedded preset; `readLook` is the
project adapter, reading the cook's platform-facing `.og/cook/look.json` report.
Other cook sidecars are binary `.ogb`. See [knowledge](../packages/knowledge/README.md) for the
integration entry points.

Generation belongs to the platform or author, never a runtime API. The engine
supplies the brief and cook; it neither calls a paid model nor overwrites
accepted source art. UI assets are pack images and icons, not CSS documents.

### 2.3 Conformance

The cook conforms imported textures, models and animation deterministically,
without changing raw sources. Import declarations can opt out with
`conform: { kind: "off" }`; reports list opt-outs. Character and effect roles
select their corresponding geometry treatment. `file.vfx2d` recipes already
author their own grid and ramps, so generated sheets bypass sprite conformance.

### 2.4 Runtime treatment

Runtime sprite outlines, palette swaps, pixel-art rotation and camera defaults
provide treatment that cannot be baked. Frame grading belongs to the look.

### 2.5 Checking

`og style check-project` reports measurements against the contract. It does not
judge taste or refuse publication on a style score. The author judges assets
and captured frames. [UI](ui.md) owns packs, slots and UI acceptance.

### 2.6 Catalogue and previews

[`looks/catalogue.json`](../packages/knowledge/looks/catalogue.json) owns
creation copy, supported views, checks, intended traits, asset specs and
authored-art requirements. Layers are `frame`, `conform`, `runtime`, `authored`;
support and missing-content descriptions must match what is available.

Five looks, every one offered to a new game, with the UI pack `og create` pairs
with each (written as og-project.json's `ui.pack` with the style's `uiSeeds`
unless `--ui` picks another), as the catalogue's `ui`
line names: low-poly (candy); cartoon (cartoon); anime (anime); pixel (pixel); neon (neon).
Realistic is the lookless default, not a sixth preset.

Previews are engine frames, not generated paintings of a promised result.
[`templates/looks/preview/`](../templates/looks/preview/README.md) owns their
capture tool. Release previews must be drawn by the packed engine on a real
GPU and match its creation document ([release](release.md)).

### 2.7 Authored sources

Material-library generation uses `og materials brief <library.ts> --json`.
Each request identifies its material/tile, source and requestHash and includes
the art brief. `material` images wrap both axes; `facade` wraps horizontally
and keeps ground/roof distinct. The author stores accepted sources under the
owning module's assets and records provenance; `og materials make` prepares
periodic colour and optional authored data maps. The engine performs no
runtime inference.

### 2.8 Auto-rig input

Auto-rigging consumes declared image layers through checked author data;
`og api show file:rig2d` locates the current skeletal declaration.

### 2.9 Audio briefs

`audioBrief` describes music cues and sound requests from creation choices;
procedural sound presets remain available without generated audio.

### 2.10 Mood

A look's mood is one of `bright`, `dark`, `warm`, `cold`, `soft`, `high-contrast` (og-bundle's `MOODS`).
The preset names its own mood; a different game mood applies its layer before
game overrides. Numeric layer values move the preset relative to the reflected
default, clamped to range; other values replace it. Layers change grading,
lighting and palette, not shape budgets, sizes, lines or motion.
Creation records style choices; mood belongs to the look rather than a
separate creation-form control.

### 2.11 Views

There are no built-in variants or aliases. Side-view, top-down and 3D are
drawing/view choices.
