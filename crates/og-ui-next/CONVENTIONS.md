# UI implementation boundaries

[docs/ui.md](../../docs/ui.md) owns the game-facing composition, styling and
acceptance contract. This file locates the implementation shared by all hosts.

## TSX to retained tree

`packages/engine/src/node/build.ts` invokes the vendored NSH JSX transform
through the native addon. Compiled components call the renderer in
`packages/engine/src/ui/rt.ts`. Component functions run once; reactive reads
are followed in expressions, accessors and memos.

The TS renderer sends ordered OGWire `UiPatch` batches through
`og_engine_ui_patch`. `UiPatchReply` carries events and refusals back.
A refused operation stops its batch after already-applied operations.
[`ui_wire.rs`](../og-api/api/ui_wire.rs) declares operations, events, material
bindings and checkpoints. `og-idl` generates both wire endpoints; there is no
UI-specific byte codec or nested JSON payload. [`rt.ts`](../../packages/engine/src/ui/rt.ts)
records typed operations; [`tree/`](src/tree/) applies them and handles input.
Mount builds the tree before its first painted frame. Strings are registered
before the first translated read.

Named presentation stores and TSX share [`signals.ts`](../../packages/engine/src/ui/signals.ts).
Values, memos and subscriber lifetimes stay in TypeScript. At host boundaries,
source values enter Rust only as an opaque IDL OGWire checkpoint beside world
snapshots. Restore updates sources in one signals batch and recomputes derived
values before subscribers run. Rust owns the retained tree, not a binding-expression
evaluator or a second store graph.

## Core owners

- [`arena`](src/arena.rs): flat node storage.
- [`classes`](src/classes.rs), [`record`](src/record.rs): utility resolution to typed records.
- [`tree`](src/tree/): mutation, layout, input and painting preparation.
- [`text`](src/text.rs): UI integration with `og-text` shaping/layout.
- [`motion`](src/motion/): presentation animation and feedback.
- [`a11y`](src/a11y.rs): accessibility data for host mirrors/adapters.
- [`layout`](src/layout.rs): declarative responsive layouts (`file.layout`, `@layouts/*`), per-breakpoint screen rules and HUD slot docking.
- [`pack`](src/pack/), [`theme`](src/theme.rs): style layers and theme values.

Class strings resolve against the active pack and scheme and are cached by
their actual inputs. There is no per-element CSS cascade. `data-*` state
variants are boolean, not arbitrary attribute-value selectors.

Layout, focus, gestures, scrolling and UI motion are presentation state, not
simulation rules. Text editing and accessibility cross the host bridge; the
browser owns its DOM mirror, and native shared-frame hosts own OS adapters.
UI intents reach gameplay through the engine's input boundary.

## Components and packs

TSX controls, components and screens live under `packages/engine/src/ui/`.
Their source owns props, events, string tables, fixtures and pack slots.
A component displays supplied data and reports intents; it never grants money,
chooses rewards or implements game rules. Stable keys identify repeated rows.

Structural classes precede `packClass` treatment. A slot painting a surface
owns its ink; artwork frames own their edges. Colour/type/spacing/motion use
named theme steps rather than embedded design literals.
Pack, theme and layout declarations are checked author TS, cooked to native
binary values (`og.UiPack`, `og.UiLayout`). Canonical content IDs are used
unchanged by look UI, style and layout loading.
Theme dimensions live in [templates/themes/dimensions](../../templates/themes/dimensions/README.md).

The default pack is generated from [design tokens](../../packages/design/README.md).
Do not edit generated pack JSON; run the owning generators and drift checks.
Inspect component fixtures across relevant schemes, sizes and input states;
passing structural tests is not visual approval.
