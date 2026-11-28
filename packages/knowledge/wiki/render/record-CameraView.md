<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="record-CameraView"></a>

### `og.CameraView` (component)

A secondary camera, as three.js's setRenderTarget or setViewport: it draws the scene from the entity's MatrixWorld (looking down its local -Z) into a render target, or without one into a viewport rect over the finished image and under the UI. Views draw lowest order first, all before the frame.

It draws what the main camera draws on its own layers. An ldr target and a viewport carry its exposure and the frame's tone curve; an hdr target carries linear radiance. Neither runs the frame's post effects; screen sprites, the UI, debug draw, trails and 2D fluids stay on the main frame.

Also known as: picture-in-picture, rear-view mirror, split screen, second camera, minimap camera

Token `og.CameraView`, registered under the schema name `og.CameraView`; its value type is `CameraView`.

| Field | Type | Default | Range | Unit | Notes | Doc |
|---|---|---|---|---|---|---|
| `target` | `RenderTarget` | `0` | — | — | — | The target it draws into; 0 draws into the viewport rect of the frame. |
| `viewportX` | `number` | `0` | 0 … 1 | — | — | The viewport's left edge, as a fraction of the frame's width (without a target). |
| `viewportY` | `number` | `0` | 0 … 1 | — | — | The viewport's top edge, as a fraction of the frame's height. |
| `viewportWidth` | `number` | `1` | 0 … 1 | — | — | The viewport's width, as a fraction of the frame's. |
| `viewportHeight` | `number` | `1` | 0 … 1 | — | — | The viewport's height, as a fraction of the frame's. |
| `fov` | `number` | `50` | 1 … 179 | `deg` | tunable | The vertical field of view, as og.Camera.fov. |
| `near` | `number` | `0.1` | ≥ 0.001 | `m` | — | The near clipping plane. |
| `far` | `number` | `2000` | ≥ 0.01 | `m` | — | The far clipping plane. |
| `zoom` | `number` | `1` | 0.01 … 100 | — | — | The zoom factor, as og.Camera.zoom. |
| `orthographic` | `boolean` | `false` | — | — | — | An orthographic projection of `height` world units. |
| `height` | `number` | `10` | ≥ 0.01 | `m` | — | The visible world height of the orthographic projection. |
| `exposure` | `number` | `1` | 0 … 16 | — | tunable | Its exposure before tone mapping (an ldr target and a viewport). |
| `layers` | `number` | `1` | — | — | — | Three.js layers, as og.Camera.layers: it draws the objects whose layers share a bit with it. |
| `order` | `number` | `0` | — | — | — | Views draw in ascending order (ties in entity order), all before the frame. |
| `clear` | `boolean` | `false` | — | — | — | Clear to clearColor instead of drawing the scene's background (sky or colour). |
| `clearColor` | `Color` | `{ r: 0, g: 0, b: 0 }` | — | — | — | The linear colour it clears to with clear. |
| `everyTicks` | `number` | `1` | — | — | — | Draw once every this many ticks (when the tick is a multiple of it); the target keeps its image between. 0 and 1 draw every frame: a security monitor at 4 costs a quarter. |
| `active` | `boolean` | `true` | — | — | — | Whether it draws. |

```rust
/// A secondary camera, as three.js's setRenderTarget or setViewport: it draws the scene from the entity's MatrixWorld (looking down its local -Z) into a render target, or without one into a viewport rect over the finished image and under the UI. Views draw lowest order first, all before the frame.
/// It draws what the main camera draws on its own layers. An ldr target and a viewport carry its exposure and the frame's tone curve; an hdr target carries linear radiance. Neither runs the frame's post effects; screen sprites, the UI, debug draw, trails and 2D fluids stay on the main frame.
#[og::aliases("picture-in-picture, rear-view mirror, split screen, second camera, minimap camera")]
#[og::component]
pub struct CameraView {
    /// The target it draws into; 0 draws into the viewport rect of the frame.
    pub target: RenderTarget,
    /// The viewport's left edge, as a fraction of the frame's width (without a target).
    #[og::min(0)]
    #[og::max(1)]
    pub viewportX: f32,
    /// The viewport's top edge, as a fraction of the frame's height.
    #[og::min(0)]
    #[og::max(1)]
    pub viewportY: f32,
    /// The viewport's width, as a fraction of the frame's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub viewportWidth: f32,
    /// The viewport's height, as a fraction of the frame's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub viewportHeight: f32,
    /// The vertical field of view, as og.Camera.fov.
    #[og::default(50)]
    #[og::min(1)]
    #[og::max(179)]
    #[og::unit(deg)]
    #[og::tunable]
    pub fov: f32,
    /// The near clipping plane.
    #[og::default(0.1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub near: f32,
    /// The far clipping plane.
    #[og::default(2000)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub far: f32,
    /// The zoom factor, as og.Camera.zoom.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    pub zoom: f32,
    /// An orthographic projection of `height` world units.
    pub orthographic: bool,
    /// The visible world height of the orthographic projection.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub height: f32,
    /// Its exposure before tone mapping (an ldr target and a viewport).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub exposure: f32,
    /// Three.js layers, as og.Camera.layers: it draws the objects whose layers share a bit with it.
    #[og::default(1)]
    pub layers: u32,
    /// Views draw in ascending order (ties in entity order), all before the frame.
    pub order: i32,
    /// Clear to clearColor instead of drawing the scene's background (sky or colour).
    pub clear: bool,
    /// The linear colour it clears to with clear.
    #[og::default(0, 0, 0)]
    pub clearColor: Color,
    /// Draw once every this many ticks (when the tick is a multiple of it); the target keeps its image between. 0 and 1 draw every frame: a security monitor at 4 costs a quarter.
    #[og::default(1)]
    pub everyTicks: u32,
    /// Whether it draws.
    #[og::default(true)]
    pub active: bool,
}
```

<sub>Module `render` line 4750</sub>
