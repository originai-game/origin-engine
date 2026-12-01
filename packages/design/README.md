# @origingame/design

The design language Origin Engine and origin-agent share. It styles the
engine's default UI pack and origin-agent surfaces (not the platform portal);
[UI](../../docs/ui.md) owns composition and accessibility. [`tokens/`](tokens/) holds one
CSS file of `:root` custom properties per surface, with a
`:root[data-scheme=dark]` block for the dark scheme. After editing a value, run
`crates/og-ui-next/scripts/gen-tokens.sh` (writes [`tokens.json`](tokens.json))
and `crates/og-ui-next/scripts/gen-pack.sh` (writes
`crates/og-ui-next/default/pack.json`); og-ui-next's tests fail on drift.
origin-agent pins this package by version.

```ts
import tokens from "@origingame/design"; // tokens.json
import "@origingame/design/tokens/color.css";
```

`bun test` checks text contrast (4.5:1), focus (3:1) and text over glass in
both schemes.

## Design language

Consumers use the tokens' named roles, never a second palette or scale.

- Content leads; floating chrome may use glass, content surfaces stay flat.
- Neutral surfaces leave hue for meaning and game roles.
- Every ground has its ink, with contrast in both schemes and over the scene.
- Type, spacing and shape use the theme's steps.
- Icon-only actions carry an accessible label.
- State is never hue alone; empty, pending and failed stay distinguishable.
- Motion gives feedback, is interruptible and respects reduced motion.
- Phone layouts keep controls reachable; density is a theme choice.
