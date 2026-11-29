<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-modular"></a>

### `og.procgen.modular`

Lay a modular kit over a 3D grid of cells: every floor, ceiling, wall face, inner and outer corner, doorway between two kinds of space and flight of stairs gets the piece the game's rules draw, turned to face its space; with a shell, those surfaces are built as meshes with a collider and walkable floors.

Also known as: modular kit, tile kit, dungeon kit, modular dungeon, 3D dungeon, interior generator, multi-level dungeon, dungeon tiles, auto tiling, wall corner pieces, blockout

```ts
og.procgen.modular(desc?: ModularDesc): Result<ModularResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `ModularDesc` | yes | The grid, its values, the rules and the shell. |

**Returns** `Result<ModularResult>`: Refused for cells or turns that are not one per cell, a size or storey not above 0, a negative weight, a shell whose slab is not under a storey or whose riser is not above 0, or stairs with no space above them.

Binding symbol `og_procgen_modular` · publish builds: kept

```rust
/// Lay a modular kit over a 3D grid of cells: every floor, ceiling, wall face, inner and outer corner, doorway between two kinds of space and flight of stairs gets the piece the game's rules draw, turned to face its space; with a shell, those surfaces are built as meshes with a collider and walkable floors.
#[og::aliases(
    "modular kit, tile kit, dungeon kit, modular dungeon, 3D dungeon, interior generator, multi-level dungeon, dungeon tiles, auto tiling, wall corner pieces, blockout"
)]
#[og::returns(
    "Refused for cells or turns that are not one per cell, a size or storey not above 0, a negative weight, a shell whose slab is not under a storey or whose riser is not above 0, or stairs with no space above them."
)]
pub fn modular(
    /// The grid, its values, the rules and the shell.
    desc: ModularDesc,
) -> Result<ModularResult> {
}
```

<sub>Module `procgen` line 3152</sub>
