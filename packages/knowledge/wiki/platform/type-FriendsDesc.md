<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`platform`](../platform.md) · [index](../index.md)

<a id="type-FriendsDesc"></a>

### `FriendsDesc` (desc struct)

How many friends.

A desc: every field may be omitted and takes its default; `{}` is valid.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `count` | `number` | `50` | 1 … 200 | — | — | At most this many, those playing this game first. |

```rust
/// How many friends.
#[og::desc]
pub struct FriendsDesc {
    /// At most this many, those playing this game first.
    #[og::default(50)]
    #[og::min(1)]
    #[og::max(200)]
    pub count: u32,
}
```

<sub>Module `platform` line 420</sub>
