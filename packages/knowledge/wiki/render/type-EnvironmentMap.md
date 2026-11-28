<!-- Generated from crates/og-api/api/ by `og api gen`. Do not edit: `og api check` fails on any difference; change crates/og-api/api/ and regenerate. -->

Module [`render`](../render.md) · [index](../index.md)

<a id="type-EnvironmentMap"></a>

### `EnvironmentMap` (handle)

A prefiltered environment map for Environment.map, from og.load.environment (a TS file.environment declaration naming an equirectangular HDR/EXR or sRGB image, a KTX2 cube map, or six faces). LDR sources keep authored background colours apart from linear lighting; hemisphere: 'upper' fills the ground, and og.load.environmentSun reports the extracted sun for a DirectionalLight.

A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.

```rust
/// A prefiltered environment map for Environment.map, from og.load.environment (a TS file.environment declaration naming an equirectangular HDR/EXR or sRGB image, a KTX2 cube map, or six faces). LDR sources keep authored background colours apart from linear lighting; hemisphere: 'upper' fills the ground, and og.load.environmentSun reports the extracted sun for a DirectionalLight.
#[og::handle]
pub struct EnvironmentMap;
```

<sub>Module `render` line 1142</sub>
