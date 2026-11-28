<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PointDesc"></a>

### `PointDesc` (desc struct)

Origin Point for something the player did.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `reason` | `string` | `""` | — | — | — | Why, as the game names it: `level.completed`, `daily.streak` (1 to 64 of letters, digits, `.`, `_` and `-`). |
| `amount` | `number` | `1` | 1 … 1000 | — | — | How many points the game asks for; the platform decides what it grants. |

```rust
/// Origin Point for something the player did.
#[og::desc]
pub struct PointDesc {
    /// Why, as the game names it: `level.completed`, `daily.streak` (1 to 64 of letters, digits, `.`, `_` and `-`).
    pub reason: String,
    /// How many points the game asks for; the platform decides what it grants.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(1000)]
    pub amount: u32,
}
```

<sub>Module `platform` line 77</sub>
