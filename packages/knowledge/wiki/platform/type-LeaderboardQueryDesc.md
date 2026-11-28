<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-LeaderboardQueryDesc"></a>

### `LeaderboardQueryDesc` (desc struct)

Which entries.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `board` | `string` | `"main"` | — | — | — | The board (default `main`). |
| `count` | `number` | `10` | 1 … 100 | — | — | How many entries: the top `count`, or `count` around the player. |

```rust
/// Which entries.
#[og::desc]
pub struct LeaderboardQueryDesc {
    /// The board (default `main`).
    #[og::default("main")]
    pub board: String,
    /// How many entries: the top `count`, or `count` around the player.
    #[og::default(10)]
    #[og::min(1)]
    #[og::max(100)]
    pub count: u32,
}
```

<sub>Module `platform` line 64</sub>
