<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`assert`](../assert.md) · [index](../index.md)

<a id="type-AssertBucket"></a>

### `AssertBucket` (struct)

One bucket of an each.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `key` | `string` | `""` | — | — | — | The bucket's key, as text. |
| `fired` | `boolean` | `false` | — | — | — | Whether its condition held once. |
| `firstTick` | `number \| null` | `null` | — | — | — | The first tick it held. |

```rust
/// One bucket of an each.
pub struct AssertBucket {
    /// The bucket's key, as text.
    pub key: String,
    /// Whether its condition held once.
    pub fired: bool,
    /// The first tick it held.
    pub firstTick: Option<u32>,
}
```

<sub>Module `assert` line 49</sub>
