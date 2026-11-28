<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-LoadSlotDesc"></a>

### `LoadSlotDesc` (desc struct)

Which slot to read, and how much of it.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `slot` | `string` | `""` | — | — | — | The slot's name, as saveSlot wrote it. |
| `metaOnly` | `boolean` | `false` | — | — | — | Read the manifest alone: the answer's text stays null (a title's Continue label, before the player asks for the world). |

```rust
/// Which slot to read, and how much of it.
#[og::desc]
pub struct LoadSlotDesc {
    /// The slot's name, as saveSlot wrote it.
    pub slot: String,
    /// Read the manifest alone: the answer's text stays null (a title's Continue label, before the player asks for the world).
    pub metaOnly: bool,
}
```

<sub>Module `platform` line 111</sub>
