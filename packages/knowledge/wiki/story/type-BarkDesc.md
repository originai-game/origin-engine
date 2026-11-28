<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-BarkDesc"></a>

### `BarkDesc` (desc struct)

A bark to ask for.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `entity` | `Entity` | `0` | — | — | — | Who barks: its og.story.barks entry, `self.` in the bark's conditions and arguments. |
| `topic` | `string` | `""` | — | — | — | The topic: one of the bark's `topic`s, such as idle or alarm. |
| `dialogue` | `string` | `""` | — | — | — | Only this dialogue's barks (empty: every loaded dialogue's). |

```rust
/// A bark to ask for.
#[og::desc]
pub struct BarkDesc {
    /// Who barks: its og.story.barks entry, `self.` in the bark's conditions and arguments.
    pub entity: Entity,
    /// The topic: one of the bark's `topic`s, such as idle or alarm.
    pub topic: String,
    /// Only this dialogue's barks (empty: every loaded dialogue's).
    pub dialogue: String,
}
```

<sub>Module `story` line 318</sub>
