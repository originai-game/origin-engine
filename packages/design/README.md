# @origingame/design

The design language Origin Engine and origin-agent share. It styles the
engine's default UI pack and origin-agent surfaces; [UI](../../docs/ui.md) owns
composition and accessibility. [`tokens/`](tokens/) holds one CSS file of
`:root` custom properties per active token family (every file is consumed by
`crates/og-ui-next/src/pack/design.rs` or `tests/tokens.test.ts`). The
default pack has one palette, a dark-toned one.

Every theme has one palette. Its `tone` (`dark` or `light`) says which kind
of palette the Rust OKLCH perceptual palette engine
(`crates/og-ui-next/src/theme/color.rs`) derives from the theme's seeds and
color variant (`tonal | vibrant | fidelity` with configurable
`neutralChroma`); it is not a switch. Regions drawn over the live scene use
the stage roles (`bg-stage`, `text-stage-fg`, `stage-*`), which read over
art in any theme.

After editing a token value, regenerate:
- `crates/og-ui-next/scripts/gen-tokens.sh` → [`tokens.json`](tokens.json)
- `crates/og-ui-next/scripts/gen-pack.sh` → `crates/og-ui-next/default/pack.json`

```ts
import tokens from "@origingame/design"; // tokens.json
import "@origingame/design/tokens/color.css";
```

`bun test` verifies WCAG AA text contrast (4.5:1) and non-text/focus contrast
(3:1) across the palette and the stage roles.

## Design language

Consumers use the tokens' named roles, never a second palette or scale.

- Game UI, not a web page: condensed game faces (Barlow Condensed display, Barlow Semi Condensed text), type readable from a couch (16 px body), solid bevelled plates with cut corners instead of frosted glass, a gold primary action, and surfaces clearly elevated (`bg` < `bg-subtle` < `layer-1` < `layer-2` < `layer-3` < `layer-4`).
- Every ground has its paired ink, contrast-verified with alpha-aware compositing.
- Type, spacing, motion, and shape follow the theme's density-aware scales.
- Icon-only actions carry an accessible label.
- State is never hue alone; empty, pending, locked, and failed stay distinguishable.
- Motion gives feedback, is interruptible, and respects reduced motion.
