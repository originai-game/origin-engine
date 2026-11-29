# Animation markers

The pinned walker runs a two-clip cross-fade and a three-clip blend.
`src/main.ts` checks each `og.AnimationEvent`'s state, layer, weight and
dominance. `tests/markers.og.ts` drives both graphs and checks repeat-run
determinism. This fixture needs its pinned model, not rendered frames.

Run `og test tests/fixtures/anim-markers` from repository root.
