# og-tween

Eased, delayed, looping, yoyo and grouped animation of reflected numeric
component fields. The `og.tween` system advances with scaled tick time unless
the tween is unscaled. Its state block saves running targets and progress.

[`src/lib.rs`](src/lib.rs) exposes installation, targets, nodes and completion
events; `timeline.rs` owns sequencing and `spring.rs` spring evaluation.
Tweens write in handle order; dead targets stop without completion events.
Game-facing methods are in `og api show tween`. UI presentation remains outside
the simulation boundary described in [design](../../docs/design.md).
