<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-place"></a>

### `og.procgen.place`

Instances placed by rules (density from fields, variable-radius Poisson, species by priority and footprint, clusters, exclusions, alignment to the ground), seamless across tiles with a halo.

Also known as: place trees, scatter by rules, procedural placement, foliage placement, species, biome scatter, PCG, Houdini scatter, density map, exclusion zones, forest, erase trees, pin instance, hand placed, clearing

```ts
og.procgen.place(desc?: PlaceDesc): Result<PlaceResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `PlaceDesc` | yes | The rectangle, its fields and the layers. |

**Returns** `Result<PlaceResult>`: Refused for a field or height array of the wrong size, a band, radius, scale or mask field naming none, a radius not above 0 or a maxRadius below it, a polygon under three points or a path under two, a pin not finite or with a zero quaternion, or a radius needing over 16,777,216 candidate cells.

Binding symbol `og_procgen_place` · publish builds: kept

```rust
/// Instances placed by rules (density from fields, variable-radius Poisson, species by priority and footprint, clusters, exclusions, alignment to the ground), seamless across tiles with a halo.
#[og::aliases(
    "place trees, scatter by rules, procedural placement, foliage placement, species, biome scatter, PCG, Houdini scatter, density map, exclusion zones, forest, erase trees, pin instance, hand placed, clearing"
)]
#[og::returns(
    "Refused for a field or height array of the wrong size, a band, radius, scale or mask field naming none, a radius not above 0 or a maxRadius below it, a polygon under three points or a path under two, a pin not finite or with a zero quaternion, or a radius needing over 16,777,216 candidate cells."
)]
pub fn place(
    /// The rectangle, its fields and the layers.
    desc: PlaceDesc,
) -> Result<PlaceResult> {
}
```

<sub>Module `procgen` line 459</sub>
