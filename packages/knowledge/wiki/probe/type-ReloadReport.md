<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`probe`](../probe.md) · [index](../index.md)

<a id="type-ReloadReport"></a>

### `ReloadReport` (struct)

What a hot reload did. Components are re-registered by name and migrated field by field through the schema.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `tick` | `number` | `0` | — | — | — | The tick the world was restored at. |
| `ms` | `number` | `0` | — | `ms` | — | From bundle swap to restored world. |
| `migrated` | `readonly string[]` | `[]` | — | — | — | Fields carried across a layout change, as `Health.hp`. |
| `dropped` | `readonly string[]` | `[]` | — | — | — | Components or fields that no longer exist, dropped with their data. |
| `warnings` | `readonly string[]` | `[]` | — | — | — | Anything else worth reading, each naming the fix. |

```rust
/// What a hot reload did. Components are re-registered by name and migrated field by field through the schema.
pub struct ReloadReport {
    /// The tick the world was restored at.
    pub tick: u32,
    /// From bundle swap to restored world.
    #[og::unit(ms)]
    pub ms: f32,
    /// Fields carried across a layout change, as `Health.hp`.
    pub migrated: List<String>,
    /// Components or fields that no longer exist, dropped with their data.
    pub dropped: List<String>,
    /// Anything else worth reading, each naming the fix.
    pub warnings: List<String>,
}
```

<sub>Module `probe` line 676</sub>
