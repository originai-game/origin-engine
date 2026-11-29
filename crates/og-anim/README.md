# og-anim

Animation over the ECS: glTF skeletons/clips, blend graphs and layered state
machines, root motion, IK, constraints, spring bones and blendshapes. `og.anim`
evaluates the pose; the renderer receives joint palettes and morph weights
through `PaletteSink`. The crate also owns `og.flipbook` and `og.skeleton2d`.

- [`src/lib.rs`](src/lib.rs): installation, assets, components and public exports.
- [`src/cooked/`](src/cooked/): runtime loaders and sample codecs.
- [`src/motion/`](src/motion/README.md): optional humanoid motion inference and weight licensing.

Games author checked `file.animgraph` and `file.rig2d` TS declarations; the cook
produces binary assets. Exact fields are in `og api show`, not a second record
catalogue here. Playback, graph states, transitions and poses live in the
`og.anim` state block, so snapshot/restore continues the same simulation.
See [determinism](../../docs/design.md#24-time-and-determinism).
