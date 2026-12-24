# rapier2d and rapier3d 0.36.1, patched

Upstream: <https://github.com/dimforge/rapier> (0.36.1 as published on
crates.io, Apache-2.0), used through the workspace's `[patch.crates-io]`. The
two crates publish the same `src`, kept here once; their `Cargo.toml` point
at it and leave out the examples, tests and dev-dependencies.

Three changes, each marked `og (PATCHED.md)` in place under
`src/dynamics/solver/joint_constraint/`. The last two are in
`generic_joint_constraint_builder.rs`, whose rows solve a joint with a
multibody's link at either end; the world counts as one as soon as a
multibody hangs from it.

- `joint_constraint_helper.rs`: the middle of an angular limit takes simba's
  `sin_cos`, libm's under `enhanced-determinism`, instead of `f32`'s. That is
  the host's: Apple's differs from libm (which wasm has) in the last bit at
  62.5 degrees, among others, and a world with such a limit parts from the
  web's in one tick.
- 2D: a body's angular response is set where it was multiplied into whatever
  the buffer held, a zero, so the joint could never turn the body.
- An angular motor drives the angle, as `motor_angular` does. It took the
  sines of half the angle and of half the target, so it pulled with half the
  stiffness, and with the host's sine.

Drop this copy when a release has all three.
