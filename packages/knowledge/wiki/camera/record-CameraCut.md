<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`camera`](../camera.md) · [index](../index.md)

<a id="record-CameraCut"></a>

### `og.CameraCut` (event)

The live virtual camera changed (sent by the og.camera system; read the tick after).

Token `og.CameraCut`, registered under the schema name `og.CameraCut`; its value type is `CameraCut`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `from` | `Entity` | `0` | — | — | — | The camera that was live (0: none). |
| `to` | `Entity` | `0` | — | — | — | The camera now live (0: none). |
| `blend` | `number` | `0` | — | `s` | — | The blend's length in seconds (0: a cut). |

```rust
/// The live virtual camera changed (sent by the og.camera system; read the tick after).
#[og::event]
pub struct CameraCut {
    /// The camera that was live (0: none).
    pub from: Entity,
    /// The camera now live (0: none).
    pub to: Entity,
    /// The blend's length in seconds (0: a cut).
    #[og::unit(s)]
    pub blend: f32,
}
```

<sub>Module `camera` line 1053</sub>
