<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="fn-virtualCursor"></a>

### `og.ui.virtualCursor`

The virtual cursor as the last frame left it; null when none is declared.

```ts
og.ui.virtualCursor(): VirtualCursor | null
```

**Returns** `VirtualCursor | null`.

Binding symbol `og_ui_virtual_cursor` · publish builds: kept

```rust
/// The virtual cursor as the last frame left it; null when none is declared.
pub fn virtualCursor() -> Option<VirtualCursor> {}
```

<sub>Module `ui` line 637</sub>
