# rapier2d and rapier3d 0.36.1, patched

Upstream: <https://github.com/dimforge/rapier> (0.36.1 as published on
crates.io, Apache-2.0), used through the workspace's `[patch.crates-io]`. The
two crates publish the same `src`, kept here once; their `Cargo.toml` point
at it and leave out the examples, tests and dev-dependencies.

Eight changes, each marked `og (PATCHED.md)` in place, the first three under
`src/dynamics/solver/joint_constraint/`. The second and third are in
`generic_joint_constraint_builder.rs`, whose rows solve a joint with a
multibody's link at either end; the world counts as one as soon as a
multibody hangs from it.

- `joint_constraint_helper.rs`: the middle of an angular limit takes simba's
  `sin_cos`, libm's under `enhanced-determinism`, instead of `f32`'s, which is
  the host's. Unpatched, with rapier alone, sin 62.5 degrees is 3f631325 on
  macOS and 3f631324 on wasm32, and an arm on a 2D hinge limited to -80..-45
  degrees is elsewhere by tick 20; limits about 0 or 30 degrees agree.
- 2D: a body's angular response is set where it was multiplied into whatever
  the buffer held, a zero, so the joint could never turn the body. Unpatched,
  an arm hinged to a fixed body swings to -174 degrees alone, and stays at 0.0
  once a second arm hangs from that body by a multibody joint.
- An angular motor drives the angle, as `motor_angular` does. It took the
  sines of half the angle and of half the target, so it pulled with half the
  stiffness, and with the host's sine. Unpatched, in 3D, a position motor of
  stiffness 60 beside a multibody moves its arm about as one of 30 does alone.
- `src/dynamics/solver/staged_island_solver/worker.rs`: a body asleep takes
  no force. `RigidBody::sleep` leaves it in its island until all of that is
  eligible, and a kinematic body in the island may never be. The solver then
  holds the sleeper as a wall, out of its contacts, yet moved it by gravity:
  unpatched, a box put to sleep on a still kinematic plate sinks into it,
  2 cm in 5 ticks.
- `src/geometry/narrow_phase/pair_management.rs`: a collider that only moved
  no longer wakes the bodies it has a contact pair with when the two solver
  groups keep the solver off that pair. Our characters are such colliders,
  moved by hand each tick; unpatched, a character standing still within the
  prediction distance of a box, or on it, wakes it on every tick.
- `src/dynamics/ccd/sweeps.rs`: the sweep of a bullet at a body that moves
  begins where the bullet was as seen from that body. The target stands at its
  end-of-step pose, and the bullet was swept from where it had been in the
  world: a bat that overtook a ball within a step hit it from behind and
  held it back.
- Soft-CCD counts how far a turn carries a body, as `RigidBody::soft_ccd_turn`,
  in the broad phase's boxes (`src/geometry/collider.rs`,
  `src/pipeline/physics_pipeline/substep.rs`) and in the pair's prediction
  (`src/geometry/narrow_phase/pair_update.rs`). It counted the linear velocity
  alone: unpatched, a rod turning about its middle passes through a ball
  however far soft-CCD looks ahead.
- `src/geometry/narrow_phase/pair_update.rs`: soft-CCD's test of the two boxes
  keeps the prediction distance. Without it a pair with soft-CCD lost the
  contacts any other pair has: unpatched, a bat 2 mm short of a ball drives it
  on the next step, and passes through it once the ball has soft-CCD.

We keep this copy ourselves; nothing is sent upstream. Drop it when a release
has all eight.
