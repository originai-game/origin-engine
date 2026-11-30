<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="system-og-systems-cameras"></a>
### `og.systems.cameras`

Camera controllers in order: og.orbitCamera, og.followCamera, og.follow2D, og.firstPersonCamera, og.panCamera, og.framingCamera. Each drives og.Camera (or `vcam`'s Transform) when its component is present: `systems: [...og.systems.cameras, ...yours]`.

```ts
const cameras: readonly System[]
```

```rust
/// Camera controllers in order: og.orbitCamera, og.followCamera, og.follow2D, og.firstPersonCamera, og.panCamera, og.framingCamera. Each drives og.Camera (or `vcam`'s Transform) when its component is present: `systems: [...og.systems.cameras, ...yours]`.
#[og::value]
pub const cameras: List<System> = value;
```

<sub>Module `systems` line 4</sub>
