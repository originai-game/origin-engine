<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`load`](../load.md) · [index](../index.md)

<a id="fn-progress"></a>

### `og.load.progress`

How far a load has arrived: a bundle og.load.bundle opened, or any handle (a cooked load answers ready at once). Answered from what the host has received, for a loading screen; natively a read completes at once.

```ts
og.load.progress(world: World, asset: Asset): Result<LoadProgress>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `world` | `World` | no | The world that owns the asset. |
| `asset` | `Asset` | no | The handle. |

**Returns** `Result<LoadProgress>`: Refused for a handle that is not alive.

Binding symbol `og_load_progress` · publish builds: kept

```rust
/// How far a load has arrived: a bundle og.load.bundle opened, or any handle (a cooked load answers ready at once). Answered from what the host has received, for a loading screen; natively a read completes at once.
#[og::returns("Refused for a handle that is not alive.")]
pub fn progress(
    /// The world that owns the asset.
    world: World,
    /// The handle.
    asset: Asset,
) -> Result<LoadProgress> {
}
```

<sub>Module `load` line 299</sub>
