<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`procgen`](../procgen.md) · [index](../index.md)

<a id="fn-noise"></a>

### `og.procgen.noise`

Noise at one point, about -1 to 1: a pure function of the desc and the point.

```ts
og.procgen.noise(desc: FbmDesc, x: number, y: number, z: number): Result<number>
```

| Parameter | Type | Optional | Doc |
|---|---|---|---|
| `desc` | `FbmDesc` | no | The seed, kind and fractal settings. |
| `x` | `number` | no | x. |
| `y` | `number` | no | y. |
| `z` | `number` | no | z (3D only). |

**Returns** `Result<number>`: Refused for a desc outside its stated ranges.

Binding symbol `og_procgen_noise` · publish builds: kept

```rust
/// Noise at one point, about -1 to 1: a pure function of the desc and the point.
#[og::returns("Refused for a desc outside its stated ranges.")]
pub fn noise(
    /// The seed, kind and fractal settings.
    desc: FbmDesc,
    /// x.
    x: f32,
    /// y.
    y: f32,
    /// z (3D only).
    z: f32,
) -> Result<f32> {
}
```

<sub>Module `procgen` line 101</sub>
