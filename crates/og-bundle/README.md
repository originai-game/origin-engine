# og-bundle

Cooked asset schemas and runtime loaders. `og-cook` writes these formats;
runtime hosts depend on this crate rather than the cook. The runtime reads
`cooked/bundle.ogb` and the blobs it names, not author source.

- [`src/format/`](src/format/): reflected blob roots, rows and type hashes.
- [`src/runtime/`](src/runtime/): `Bundle`, asset loading and plain scene data.
- [`src/look/`](src/look/): native look values and palette handling.
- [`src/lib.rs`](src/lib.rs): codecs and feature modules.

The default build supports wasm without C. `transcode` enables native Basis
transcoding; `basis` supports cook-side wrapping. Animation and tilemap loaders
are integrated through their owning crates. [Design](../../docs/design.md#25-scenes-and-assets)
owns the author-to-runtime pipeline; [og-blob](../og-blob/README.md) owns the container.
