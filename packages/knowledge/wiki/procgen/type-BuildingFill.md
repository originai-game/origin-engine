<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="type-BuildingFill"></a>

### `BuildingFill` (enum)

What fills an opening inside its frame.

A string: one of the variants below. The zero value is `"none"`.

| Variant | Doc |
|---|---|
| `"none"` | Nothing: an open doorway or arch. |
| `"glass"` | A pane (`glass`), one face facing out (give its material doubleSided and an opacity or transmission), solid. |
| `"leaf"` | A door leaf: no part of the building's meshes or collision but its own mesh in BuildingResult.leaves, which the game swings. |

```rust
/// What fills an opening inside its frame.
pub enum BuildingFill {
    /// Nothing: an open doorway or arch.
    none,
    /// A pane (`glass`), one face facing out (give its material doubleSided and an opacity or transmission), solid.
    glass,
    /// A door leaf: no part of the building's meshes or collision but its own mesh in BuildingResult.leaves, which the game swings.
    leaf,
}
```

<sub>Module `procgen` line 2678</sub>
