<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingGroupSide"></a>

### `BuildingGroupSide` (enum)

Which side of a group's main piece a satellite stands at.

A string: one of the variants below. The zero value is `"front"`.

| Variant | Doc |
|---|---|
| `"front"` | The side the main piece faces. |
| `"back"` | Its back. |
| `"left"` | Its own left: its frame's +x, with +z the way it faces. |
| `"right"` | Its own right. |

```rust
/// Which side of a group's main piece a satellite stands at.
pub enum BuildingGroupSide {
    /// The side the main piece faces.
    front,
    /// Its back.
    back,
    /// Its own left: its frame's +x, with +z the way it faces.
    left,
    /// Its own right.
    right,
}
```

<sub>Module `procgen` line 2996</sub>
