<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-building"></a>

### `og.procgen.building`

Build a whole building on a plot: foundation conformed to the ground, storeys with setbacks, facades split into parts with openings, a roof of six kinds over any simple footprint, rooms with doors and stairs, furnishing hooks the game's rules fill. Returns meshes by label, a collision mesh, walkable floors, the pieces to place and the room graph.

Also known as: procedural building, house generator, building generator, facade, floor plan, rooms, interior generation, roof, straight skeleton, foundation on slope, modular building, plot

```ts
og.procgen.building(desc?: BuildingDesc): Result<BuildingResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `BuildingDesc` | yes | The plot, the ground, the massing, the facades, the roof and the interior. |

**Returns** `Result<BuildingResult>`: Refused for a footprint that has no area or crosses itself, a storey, opening or facade value outside its range, an index naming nothing, an opening wider than its part or above its ceiling, a storey too small for its rooms, or stairs that fit along no wall of their room.

Binding symbol `og_procgen_building` · publish builds: kept

```rust
/// Build a whole building on a plot: foundation conformed to the ground, storeys with setbacks, facades split into parts with openings, a roof of six kinds over any simple footprint, rooms with doors and stairs, furnishing hooks the game's rules fill. Returns meshes by label, a collision mesh, walkable floors, the pieces to place and the room graph.
#[og::aliases(
    "procedural building, house generator, building generator, facade, floor plan, rooms, interior generation, roof, straight skeleton, foundation on slope, modular building, plot"
)]
#[og::returns(
    "Refused for a footprint that has no area or crosses itself, a storey, opening or facade value outside its range, an index naming nothing, an opening wider than its part or above its ceiling, a storey too small for its rooms, or stairs that fit along no wall of their room."
)]
pub fn building(
    /// The plot, the ground, the massing, the facades, the roof and the interior.
    desc: BuildingDesc,
) -> Result<BuildingResult> {
}
```

<sub>Module `procgen` line 3051</sub>
