<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-EditFlattenSide"></a>

### `EditFlattenSide` (enum)

Which way a flatten moves the ground.

A string: one of the variants below. The zero value is `"both"`.

| Variant | Doc |
|---|---|
| `"both"` | Up and down. |
| `"up"` | Only up: fills ground below the height. |
| `"down"` | Only down: cuts ground above it. |

```rust
/// Which way a flatten moves the ground.
pub enum EditFlattenSide {
    /// Up and down.
    both,
    /// Only up: fills ground below the height.
    up,
    /// Only down: cuts ground above it.
    down,
}
```

<sub>Module `procgen` line 1554</sub>
