<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`world`](../world.md) · [index](../index.md)

<a id="type-SaveSpawnDesc"></a>

### `SaveSpawnDesc` (desc struct)

An entity a migration adds to a save.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | A unique name; empty leaves it unnamed. |
| `components` | `WireValue` | `null` | — | — | — | Its components by type name, each a value of the type as this build declares it (`{ "og.Transform": {}, Chest: { gold: 5 } }`). |

```rust
/// An entity a migration adds to a save.
#[og::desc]
pub struct SaveSpawnDesc {
    /// A unique name; empty leaves it unnamed.
    pub name: String,
    /// Its components by type name, each a value of the type as this build declares it (`{ "og.Transform": {}, Chest: { gold: 5 } }`).
    pub components: WireValue,
}
```

<sub>Module `world` line 83</sub>
