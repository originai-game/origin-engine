# The art contract

A project without a look renders realistically with no asset constraints; a
look adds render resources and an asset contract. The UI pack is separate
([UI](ui.md) §3.2). Genre never picks a style.
[`art.rs`](../crates/og-api/api/art.rs) owns fields and defaults; a zero
constraint imposes none.

## 2. Art pipeline

### 2.1 Art resources

Presets live in `templates/looks/`; a game's look extends one.

### 2.2 Briefs and platform boundary

[`brief.ts`](../packages/knowledge/scripts/brief.ts) is a platform contract.
The engine never calls a model or overwrites accepted source art.

### 2.3 Conformance

The cook conforms imports deterministically and never changes raw sources.

### 2.4 Runtime treatment

Frame grading belongs to the look.

### 2.5 Checking

`og inspect art` measures and judges nothing.

### 2.6 Catalogue and previews

[`looks/catalogue.json`](../packages/knowledge/looks/catalogue.json) owns the
creation looks; previews are engine frames.

### 2.7 Authored sources

`og brief materials`, then `og bake materials`.

### 2.8 Auto-rig input

`og api show file:rig2d`.

### 2.9 Audio briefs

`audioBrief` in `brief.ts`.

### 2.10 Mood

A mood layer changes grading, lighting and palette only.

### 2.11 Views

Side-view, top-down and 3D are drawing choices, not look variants.

## 3. Effect packs

[`scripts/vfx-pack.ts`](../scripts/vfx-pack.ts) and the
[installer](../packages/engine/src/node/vfx-pack.ts) own validation; the
installer refuses unsafe paths and rolls back on failure. Review sheets on a
hardware GPU ([CI](ci.md#the-gpu-host)); the script takes GPU locks itself.
