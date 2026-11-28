<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-GiMethod"></a>

### `GiMethod` (enum)

How GlobalIllumination bounces the light.

A string: one of the variants below. The zero value is `"screen"`.

| Variant | Doc |
|---|---|
| `"screen"` | In screen space: rays through the depth-normal prepass take the light the previous frame showed where they hit. Fine detail and contact, but nothing from off screen or behind what the screen shows. |
| `"probes"` | With probes: a grid of probes around the camera, each casting rays through a simplified copy of the scene (meshes and terrains) every few frames, gathers light from every side, sky included; every lit surface takes its ambient light from the nearby probes that see it. Coarse: probeSpacing apart. |
| `"both"` | Probes for the light from the whole scene and the sky, the screen-space rays for the detail they see. |

```rust
/// How GlobalIllumination bounces the light.
pub enum GiMethod {
    /// In screen space: rays through the depth-normal prepass take the light the previous frame showed where they hit. Fine detail and contact, but nothing from off screen or behind what the screen shows.
    screen,
    /// With probes: a grid of probes around the camera, each casting rays through a simplified copy of the scene (meshes and terrains) every few frames, gathers light from every side, sky included; every lit surface takes its ambient light from the nearby probes that see it. Coarse: probeSpacing apart.
    probes,
    /// Probes for the light from the whole scene and the sky, the screen-space rays for the detail they see.
    both,
}
```

<sub>Module `render` line 1756</sub>
