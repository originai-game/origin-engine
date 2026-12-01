# @origingame/design

The design language Origin Engine and origin-agent share
([`design-language.md`](design-language.md)). [`tokens/`](tokens/) holds one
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
