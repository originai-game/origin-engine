<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`ui`](../ui.md) · [index](../index.md)

<a id="type-UiPatch"></a>

### `UiPatch` (struct)

The renderer's OGWire request. Checkpoints are opaque OGWire bytes in Rust, owned and evaluated by TypeScript.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `ops` | `readonly UiOp[]` | `[]` | — | — | — | Mutations in application order. |
| `checkpoint` | `Uint8Array \| null` | `null` | — | — | — | Updated checkpoint, when TS source values changed. |
| `stores` | `boolean` | `false` | — | — | — | A store-only exchange must not instantiate the retained tree or drain its events. |

```rust
/// The renderer's OGWire request. Checkpoints are opaque OGWire bytes in Rust, owned and evaluated by TypeScript.
pub struct UiPatch {
    /// Mutations in application order.
    pub ops: List<UiOp>,
    /// Updated checkpoint, when TS source values changed.
    pub checkpoint: Option<Uint8Array>,
    /// A store-only exchange must not instantiate the retained tree or drain its events.
    pub stores: bool,
}
```

<sub>Module `ui` line 1109</sub>
