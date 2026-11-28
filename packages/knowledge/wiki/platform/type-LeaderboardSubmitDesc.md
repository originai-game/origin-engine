<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-LeaderboardSubmitDesc"></a>

### `LeaderboardSubmitDesc` (desc struct)

A score.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `board` | `string` | `"main"` | — | — | — | The board (default `main`). |
| `score` | `number \| null` | `null` | — | — | — | The score, or a time in seconds for an ascending board. Required: a desc without one is refused, never submitted as 0. |
| `order` | `PlatformOrder` | `"desc"` | — | — | — | How the board sorts, fixed by its first submission. |

```rust
/// A score.
#[og::desc]
pub struct LeaderboardSubmitDesc {
    /// The board (default `main`).
    #[og::default("main")]
    pub board: String,
    /// The score, or a time in seconds for an ascending board. Required: a desc without one is refused, never submitted as 0.
    pub score: Option<f64>,
    /// How the board sorts, fixed by its first submission.
    pub order: PlatformOrder,
}
```

<sub>Module `platform` line 52</sub>
