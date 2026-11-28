<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-PlatformOrder"></a>

### `PlatformOrder` (enum)

How a leaderboard sorts; the first submission to a board fixes it.

A string: one of the variants below. The zero value is `"desc"`.

| Variant | Doc |
|---|---|
| `"desc"` | Higher is better (scores). |
| `"asc"` | Lower is better (times). |

```rust
/// How a leaderboard sorts; the first submission to a board fixes it.
pub enum PlatformOrder {
    /// Higher is better (scores).
    desc,
    /// Lower is better (times).
    asc,
}
```

<sub>Module `platform` line 22</sub>
