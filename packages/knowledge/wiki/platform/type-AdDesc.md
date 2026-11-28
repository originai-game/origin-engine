<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-AdDesc"></a>

### `AdDesc` (desc struct)

An ad to show.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `kind` | `AdKind` | `"rewarded"` | — | — | — | Rewarded or interstitial (default rewarded). |
| `placement` | `string` | `"default"` | — | — | — | Where in the game, as the game names it (`level.end`, `continue`): 1 to 64 of letters, digits, `.`, `_` and `-` (default `default`). |

```rust
/// An ad to show.
#[og::desc]
pub struct AdDesc {
    /// Rewarded or interstitial (default rewarded).
    pub kind: AdKind,
    /// Where in the game, as the game names it (`level.end`, `continue`): 1 to 64 of letters, digits, `.`, `_` and `-` (default `default`).
    #[og::default("default")]
    pub placement: String,
}
```

<sub>Module `platform` line 399</sub>
