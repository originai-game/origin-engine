<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-RoomDesc"></a>

### `RoomDesc` (desc struct)

A room to create.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `name` | `string` | `""` | — | — | — | What the room is called (at most 64 of letters, digits, `.`, `_` and `-`); empty for none. The host gives the room its id. |
| `capacity` | `number` | `2` | 1 … 16 | — | — | The most peers it takes. |

```rust
/// A room to create.
#[og::desc]
pub struct RoomDesc {
    /// What the room is called (at most 64 of letters, digits, `.`, `_` and `-`); empty for none. The host gives the room its id.
    pub name: String,
    /// The most peers it takes.
    #[og::default(2)]
    #[og::min(1)]
    #[og::max(16)]
    pub capacity: u32,
}
```

<sub>Module `platform` line 709</sub>
