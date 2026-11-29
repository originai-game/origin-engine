# Humanoid motion

Pose-conditioned motion generation distilled from NVIDIA MotionBricks.
`contract.rs` owns tensor/pose conventions; `gpu/` and `cpu.rs` implement
inference; `runner/` batches work; `soma.rs` retargets and plants feet.
The game-facing contract is [`motion.rs`](../../../og-api/api/motion.rs).

GPU is the default backend. The explicit CPU backend runs across lanes with
work spread over ticks. Neither holds simulation waiting for a generation;
generated poses and readiness are presentation, outside world hashes/snapshots.
The engine's `motion.json` pins on-demand weights; a project using motion cooks
them as `cooked/motion/model.ogb`. No trained weights are stored in Git.

## The bundle

One current safetensors shape written by og-motion-train's `scripts/export.py`
(config has `student` and `decoder`, no format revision): `student.*` and `decoder.*` in PyTorch state-dict names,
the teacher's frozen `codebook` [5,16,32], motion statistics `stats.mean`
and `stats.std` [370] and T-pose offsets [30,3,3]. 70.6 MB in f32, 35 MB in
f16. The codebook, statistics and
offsets are NVIDIA's: the bundle's `attribution` metadata ("Licensed by
NVIDIA Corporation under the NVIDIA Open Model Agreement.") travels with
any redistribution. No weights are in this repository.

## Licensing of the weights

- The test fixtures (`tests/motion/fixtures/`) hold no trained, captured or NVIDIA
  number: og-motion-train's `scripts/make_fixture.py` writes them from a
  fixed seed (random weights, codebook, statistics and offsets; synthetic
  poses), and a rerun gives the same bytes.
- The trained student and decoder are distilled from NVIDIA MotionBricks'
  outputs, on target poses from og-motion-train's own motion library (no
  Bones sample motion, whose licence is evaluation-only). The NVIDIA Open
  Model Agreement has no clause on training with outputs ("NVIDIA does not
  claim ownership to any outputs"), and NVIDIA's permission is reported by
  the owner; it is to be kept in writing before a game ships the weights.
  The bundle carries the attribution either way.

## Verification

`crates/og-anim/tests/motion/` covers shaders and GPU inference;
`tests/fixtures/motion-feet/` supplies drawn-rig presentation coverage.
Missing GPU evidence is unchecked; [CI](../../../../docs/ci.md) owns GPU review.
