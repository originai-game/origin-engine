<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`story`](../story.md) · [index](../index.md)

<a id="type-SpeakerView"></a>

### `SpeakerView` (struct)

Who speaks a line.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | The speaker's id (`narrator` for the narrator). |
| `name` | `string` | `""` | — | — | — | Its name, resolved in the active locale (empty for the narrator). |
| `entity` | `Entity` | `0` | — | — | — | The entity playing it (StartDesc.cast; 0: none). |
| `portrait` | `string` | `""` | — | — | — | A portrait image's asset path (empty: none). |
| `expression` | `string` | `""` | — | — | — | The portrait's variant: the line's `expression`, else the speaker's. |
| `side` | `string` | `""` | — | — | — | left, right or center (VN staging). |

```rust
/// Who speaks a line.
pub struct SpeakerView {
    /// The speaker's id (`narrator` for the narrator).
    pub id: String,
    /// Its name, resolved in the active locale (empty for the narrator).
    pub name: String,
    /// The entity playing it (StartDesc.cast; 0: none).
    pub entity: Entity,
    /// A portrait image's asset path (empty: none).
    pub portrait: String,
    /// The portrait's variant: the line's `expression`, else the speaker's.
    pub expression: String,
    /// left, right or center (VN staging).
    pub side: String,
}
```

<sub>Module `story` line 136</sub>
