<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-poissonDisk"></a>

### `og.procgen.poissonDisk`

Poisson-disk points in [0, width) × [0, height), in the order they were placed.

Also known as: blue noise, scatter points, even distribution, object placement, minimum distance sampling

```ts
og.procgen.poissonDisk(desc?: PoissonDesc): Result<readonly Vector2[]>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `PoissonDesc` | yes | The area, the radius and the seed. |

**Returns** `Result<readonly Vector2[]>`: Refused for a size or radius that is not finite and above 0, or a radius so small the area needs more than 16,777,216 grid cells.

Binding symbol `og_procgen_poisson_disk` · publish builds: kept

```rust
/// Poisson-disk points in [0, width) × [0, height), in the order they were placed.
#[og::aliases(
    "blue noise, scatter points, even distribution, object placement, minimum distance sampling"
)]
#[og::returns(
    "Refused for a size or radius that is not finite and above 0, or a radius so small the area needs more than 16,777,216 grid cells."
)]
pub fn poissonDisk(
    /// The area, the radius and the seed.
    desc: PoissonDesc,
) -> Result<List<Vector2>> {
}
```

<sub>Module `procgen` line 216</sub>
#### Example: `content/scatter/pines.ts`

A worked example `og api gen` cooks: `base/scatter/pines` (scatter, 1 cooked output).

```ts
import { file, procgen, ref } from "@origingame/engine/author";

// Trees placed over the island: Poisson-disk points at least 12 m apart,
// dropped onto the terrain's surface and turned up to its normal.
const points = procgen.poissonDisk({ width: 240, height: 240, radius: 12, seed: 5 });
if (!points.ok) throw new Error(points.reason);
const positions = points.value.flatMap(p => [p.x - 120, 0, p.y - 120]);

export default file.scatter({
  target: { kind: "model", asset: ref("base/models/pine") },
  positions,
  project: ref("base/terrain/island"),
  align: true,
});
```

