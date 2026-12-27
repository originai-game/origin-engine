# rapier2d and rapier3d 0.36.1, patched

Upstream: <https://github.com/dimforge/rapier> (0.36.1 as published on
crates.io, Apache-2.0), used through the workspace's `[patch.crates-io]`. The
two crates publish the same `src`, kept here once; their `Cargo.toml` point
at it and leave out the examples, tests and dev-dependencies.

Fifteen changes, each marked `og (PATCHED.md)` in place, the first three under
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
- `src/geometry/narrow_phase/inner_edges.rs`: what slides over flat ground meets
  no edge within it. parry sees to that for triangle meshes and, from above,
  for one 3D height field; this for the rest:
  - A 3D height field that fixes its inner edges is met from either side.
    Unpatched, everything that comes from below passes through the field. A
    shape whose center is above it meets its upper side alone, and the sweep of
    a fast body (`src/dynamics/ccd/sweeps.rs`) takes the field for one-sided
    under the same condition, no longer always.
  - 3D height fields that lie beside one another, and fixed boxes in a row in
    2D, know each other: `joined_grounds` in `contacts.rs` lists the grounds
    each collider has a pair with. Unpatched, a box that slides at 10 m/s over
    the seam of two fields goes 4.7 m aside.
  - 2D height fields and polylines have the ways their segments may push.
    Unpatched, a ball that rolls at 10 m/s over a flat one is thrown up 1 m.
    parry's search also takes a face that just touches a segment for apart at
    times; `lay_flat` asks again.
- `src/dynamics/solver/solver_body.rs` and `contact_constraint/`: a body that
  turns freely (`allow_fast_rotation`) is held from its center, and friction
  keeps to its velocity. The solver carried its contact points around with it
  over the substeps, right for a corner and wrong for a ball: unpatched, one of
  0.11 m that rolls at 30 m/s runs 58 mm deep in the ground.
- `src/dynamics/ccd/sweeps.rs`: in 3D a sweep that starts in touch is tried
  again with a small ball about the center, as in 2D and against meshes, and a
  cylinder or a cone is swept as the 16 corners of its rims, not by the
  nonlinear cast. Unpatched, at 200 m/s 46 of 100 tumbling cylinders and 7 of
  100 boxes pass a plate of 4 cm.
- `src/dynamics/ccd/`: the sweep of a bullet at a body that moves begins where
  the bullet was as seen from that body. The target stands at its end-of-step
  pose, and the bullet was swept from where it had been in the world: a bat
  that overtook a ball within a step hit it from behind and held it back.
- Soft-CCD (`src/geometry/narrow_phase/pair_update.rs`): what lies beyond the
  prediction distance is a contact only if a sweep of the two, turning included
  (`meeting` in `src/dynamics/ccd/sweeps.rs`), says they touch within the step,
  and the contact is found where they do. Unpatched it is found where the two
  are nearest now: a ball that would pass 3 cm beside a corner is turned away.
  What each step may reach follows the velocities of that step, the turn and
  the ways of the others (`refresh_soft_ccd_aabbs` in
  `src/pipeline/physics_pipeline/substep.rs`): unpatched, a rod that turns
  about its middle passes through a ball.
- `src/geometry/narrow_phase/pair_update.rs`: a pair with voxels has its
  contacts listed anew whenever they are, as every other shape of many parts.
  A ball or a convex shape on voxels keeps no workspace, by which such pairs
  were told. Unpatched, a ball that rolls from one voxel shape onto the next
  panics in the solver graph.

- `src/geometry/narrow_phase/pair_update.rs`: a pair with voxels that has no
  contact is looked at again on every step. Such a pair is otherwise left alone
  until it moved by the prediction distance, 2 cm, for the two are farther apart
  than that; but parry finds what a ball has with voxels within half of it, and
  a compound only what overlaps. Unpatched, a ball that a sweep stopped at the
  ground goes on through it, 2 of 200 from various heights at 60 m/s.
- `src/dynamics/ccd/sweeps.rs`: what meets voxels is swept against their cubes,
  not cast as a whole by the nonlinear cast. Unpatched, at 60 m/s 63 of 400
  tumbling cylinders pass a floor of voxels 1 m thick.
- `src/geometry/narrow_phase/inner_edges.rs`: a cube of voxels does not push a
  ball toward the cube beside it. Unpatched, a ball that lies on an edge of
  several cubes is pushed along it from their seam: one that lay still on steps
  for a minute rolled 7 m down them.
- `src/dynamics/solver/staged_island_solver/{init,sync}.rs`: a single worker
  takes each stage's range in order, without a Rayon scope, stealing cursors
  or atomic read-modify-write operations. The multi-worker stages are unchanged.

We keep this copy ourselves; nothing is sent upstream. Drop it when a release
has all fifteen.
