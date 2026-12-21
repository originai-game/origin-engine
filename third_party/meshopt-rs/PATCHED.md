# meshopt-rs 0.1.2, patched

Upstream: <https://github.com/yzsolt/meshopt-rs> (`meshopt-rs` 0.1.2 as
published on crates.io, MIT, `LICENSE` here from the crate), a pure Rust
port of meshoptimizer at its v0.15 feature level. The runtime simplifies
meshes made at run time with it, on every host including wasm, where the
C meshoptimizer the cook links is not built. Only `src/`, `LICENSE` and
`README.md` are kept; the benches, examples and codec tool are not.

Four changes to `simplify::simplify`, marked `og (PATCHED.md)` in place;
the first two follow later meshoptimizer releases:

- It takes `result_error: Option<&mut f32>` and writes the largest error a
  performed collapse added, linear and relative to the mesh's extent
  (meshoptimizer 0.17's `result_error`), so a level can be chosen by its
  measured error.
- A collapse that turns one of the moved vertex's remaining triangles by
  more than about 75 degrees is refused (meshoptimizer 0.16's
  `hasTriangleFlips`, over a per-pass triangle fan of the current index
  buffer by position).
- It takes `triangle_source: Option<&mut [u32]>`, one slot per input
  triangle, and writes the input triangle each output triangle remains of,
  corners in the same order. The caller simplifies a mesh welded by
  position and uses it to pick each corner's normal and texture wedge from
  the unwelded original.
- A pass whose collapses remove no triangle ends the reduction where
  upstream asserts. A mesh whose seams split vertices (texture or normal
  seams) can produce such a pass; the engine welds by position first so it
  should not occur, but an engine must not abort on a mesh it was given.
