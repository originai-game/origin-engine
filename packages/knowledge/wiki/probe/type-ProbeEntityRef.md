<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ProbeEntityRef"></a>

### `ProbeEntityRef` (struct)

One entity the probe publishes in state().

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its probe id. |
| `label` | `string` | `""` | — | — | optional | A person-facing name. |

```rust
/// One entity the probe publishes in state().
pub struct ProbeEntityRef {
    /// Its probe id.
    pub id: String,
    /// A person-facing name.
    #[og::optional]
    pub label: String,
}
```

<sub>Module `probe` line 97</sub>
