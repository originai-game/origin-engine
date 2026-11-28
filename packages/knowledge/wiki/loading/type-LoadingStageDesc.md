<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`loading`](../loading.md) · [index](../index.md)

<a id="type-LoadingStageDesc"></a>

### `LoadingStageDesc` (desc struct)

A stage of the game's own loading (og.loading.stage).

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | The stage's id, such as `assets` or `level`; `done` is og.loading.done. |
| `fraction` | `number` | `0` | 0 … 1 | — | — | How far the stage is, 0 to 1. |
| `label` | `string` | `""` | — | — | — | Text for a loader to show, in the player's language (empty: the page's own words). |

```rust
/// A stage of the game's own loading (og.loading.stage).
#[og::desc]
pub struct LoadingStageDesc {
    /// The stage's id, such as `assets` or `level`; `done` is og.loading.done.
    pub id: String,
    /// How far the stage is, 0 to 1.
    #[og::min(0)]
    #[og::max(1)]
    pub fraction: f32,
    /// Text for a loader to show, in the player's language (empty: the page's own words).
    pub label: String,
}
```

<sub>Module `loading` line 14</sub>
