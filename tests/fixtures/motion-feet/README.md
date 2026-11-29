# Motion feet

Two humanoid rigs traverse an authored walk/run/jump/turn course using
`og.motion`; `src/main.ts` owns goals and assertions. `tests/feet.og.ts`
reads drawn-foot diagnostics. It needs a real renderer and motion weights;
without rendering its frame checks are unchecked. Weights are fetched on
demand through the engine's motion pin, not bundled in the checkout.

Engine presentation tests use this course to check that delayed GPU motion
readbacks never hold simulation or change world hashes. See
[CI](../../../docs/ci.md#the-gpu-host) for GPU evidence requirements and
`LICENSES.md` for the rigs' licences.
