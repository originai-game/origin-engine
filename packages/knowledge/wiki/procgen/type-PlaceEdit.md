<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-PlaceEdit"></a>

### `PlaceEdit` (union)

A hand edit over placed copies, run after every layer is placed and in order, each over what the edits before it left. Edits never move the copies they keep, and each reads only a copy's own position, so tiles agree.

Tagged by `kind`.

| Case | Payload | Doc |
|---|---|---|
| `kind: "exclude"` | [`PlaceAreaEdit`](../procgen/type-PlaceAreaEdit.md#type-PlaceAreaEdit) | Erase the copies inside an area. |
| `kind: "include"` | [`PlaceAreaEdit`](../procgen/type-PlaceAreaEdit.md#type-PlaceAreaEdit) | Erase the copies outside an area. |
| `kind: "pin"` | [`PlacePinEdit`](../procgen/type-PlacePinEdit.md#type-PlacePinEdit) | Pin copies placed by hand. |

```rust
/// A hand edit over placed copies, run after every layer is placed and in order, each over what the edits before it left. Edits never move the copies they keep, and each reads only a copy's own position, so tiles agree.
#[og::union(tag = "kind")]
pub enum PlaceEdit {
    /// Erase the copies inside an area.
    exclude(PlaceAreaEdit),
    /// Erase the copies outside an area.
    include(PlaceAreaEdit),
    /// Pin copies placed by hand.
    pin(PlacePinEdit),
}
```

<sub>Module `procgen` line 396</sub>
