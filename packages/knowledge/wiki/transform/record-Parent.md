<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`transform`](../transform.md) · [index](../index.md)

<a id="record-Parent"></a>

### `og.Parent` (component)

The entity this one's Transform is relative to. Set by SpawnDesc.parent.

Token `og.Parent`, registered under the schema name `og.Parent`; its value type is `Parent`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | The parent. |

```rust
/// The entity this one's Transform is relative to. Set by SpawnDesc.parent.
#[og::component]
pub struct Parent {
    /// The parent.
    pub entity: Entity,
}
```

<sub>Module `transform` line 21</sub>
