<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ExpectReport"></a>

### `ExpectReport` (struct)

The expectations evaluated since the last call.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `passed` | `number` | `0` | — | — | — | Those that held. |
| `failed` | `number` | `0` | — | — | — | Those that did not. |
| `unchecked` | `number` | `0` | — | — | — | Those that needed a renderer. |
| `results` | `readonly ExpectResult[]` | `[]` | — | — | — | Each, in order. |

```rust
/// The expectations evaluated since the last call.
pub struct ExpectReport {
    /// Those that held.
    pub passed: u32,
    /// Those that did not.
    pub failed: u32,
    /// Those that needed a renderer.
    pub unchecked: u32,
    /// Each, in order.
    pub results: List<ExpectResult>,
}
```

<sub>Module `probe` line 1218</sub>
