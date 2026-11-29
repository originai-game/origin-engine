<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-AchievementProgressDesc"></a>

### `AchievementProgressDesc` (desc struct)

Progress towards an achievement.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `id` | `string` | `""` | — | — | — | The achievement's id (1 to 64 of letters, digits, `.`, `_` and `-`). |
| `percent` | `number` | `0` | 0 … 100 | — | — | How far, 0 to 100: 100 unlocks it. Progress never goes back (a lower value keeps the higher one). |

```rust
/// Progress towards an achievement.
#[og::desc]
pub struct AchievementProgressDesc {
    /// The achievement's id (1 to 64 of letters, digits, `.`, `_` and `-`).
    pub id: String,
    /// How far, 0 to 100: 100 unlocks it. Progress never goes back (a lower value keeps the higher one).
    #[og::min(0)]
    #[og::max(100)]
    pub percent: f64,
}
```

<sub>Module `platform` line 484</sub>
