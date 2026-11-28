<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-DrawnEntity"></a>

### `DrawnEntity` (struct)

One entity of dump_drawn.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | Its probe id. |
| `name` | `string \| null` | `null` | — | — | — | Its name. |
| `visible` | `boolean \| null` | `null` | — | — | — | As Visibility.visible. |
| `reason` | `DrawReason` | `"drawn"` | — | — | — | As Visibility.reason. |
| `detail` | `string` | `""` | — | — | optional | As Visibility.detail. |
| `drawn` | `number` | `0` | — | — | — | As Visibility.drawn. |
| `culled` | `number` | `0` | — | — | — | As Visibility.culled. |

```rust
/// One entity of dump_drawn.
pub struct DrawnEntity {
    /// Its probe id.
    pub id: String,
    /// Its name.
    pub name: Option<String>,
    /// As Visibility.visible.
    pub visible: Option<bool>,
    /// As Visibility.reason.
    pub reason: DrawReason,
    /// As Visibility.detail.
    #[og::optional]
    pub detail: String,
    /// As Visibility.drawn.
    pub drawn: u32,
    /// As Visibility.culled.
    pub culled: u32,
}
```

<sub>Module `probe` line 688</sub>
