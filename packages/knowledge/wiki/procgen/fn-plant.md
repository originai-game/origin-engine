<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-plant"></a>

### `og.procgen.plant`

Grow a deterministic procedural tree, shrub or flower into GPU-ready TypedArray mesh buffers (pass directly to og.render.bufferGeometry).

Also known as: procedural tree, generate plant, foliage mesh, ez-tree, bush

```ts
og.procgen.plant(desc?: PlantDesc): Result<PlantMeshResult>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `PlantDesc` | yes | Growth habit, branch levels, leaves and flowers. |

**Returns** `Result<PlantMeshResult>`: Refused if parameters are invalid or exceed branch/leaf limits.

Binding symbol `og_procgen_plant` · publish builds: kept

```rust
/// Grow a deterministic procedural tree, shrub or flower into GPU-ready TypedArray mesh buffers (pass directly to og.render.bufferGeometry).
#[og::aliases("procedural tree, generate plant, foliage mesh, ez-tree, bush")]
#[og::returns("Refused if parameters are invalid or exceed branch/leaf limits.")]
pub fn plant(
    /// Growth habit, branch levels, leaves and flowers.
    desc: PlantDesc,
) -> Result<PlantMeshResult> {
}
```

<sub>Module `procgen` line 1274</sub>
