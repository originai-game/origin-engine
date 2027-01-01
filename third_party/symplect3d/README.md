# symplect3d

https://github.com/tuzuminami/symplect3d at `59861e716594bfea28c09a228ce7fc1153f530a6`, MIT.

`crates/og-shape/src/mesh/worn.rs` follows `src/skinning/transfer.rs` and
`transfer/energy.rs`; `worn/cholesky.rs` is `src/skinning/cholesky.rs`, changed.

`crates/og-render-data/src/particles/blade.rs`, and `blade_fall` in
`crates/og-render-data/shaders/particles_sim.wgsl`, take the implicit steps of
the falling plate in `src/leaf.rs`, in one plane instead of three dimensions.
