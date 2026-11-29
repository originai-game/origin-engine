<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFill"></a>

### `BuildingFill` (enum)

What fills an opening inside its frame.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | Nothing: an open doorway or arch. |
| `"glass"` | A pane (`glass`), solid. |
| `"leaf"` | A door leaf (`leaf`), drawn but not collided: the game opens it. |

```rust
/// What fills an opening inside its frame.
pub enum BuildingFill {
    /// Nothing: an open doorway or arch.
    none,
    /// A pane (`glass`), solid.
    glass,
    /// A door leaf (`leaf`), drawn but not collided: the game opens it.
    leaf,
}
```

<sub>Module `procgen` line 2060</sub>
