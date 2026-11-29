# og-timeline

Paths and timeline data/evaluation, without ECS ownership. `og-runtime` applies
them through `og.path` and `og.timeline`; the cook consumes checked TS timeline
declarations and caption imports into binary blobs.

[`src/lib.rs`](src/lib.rs) exposes arc-length paths, native tracks, caption
import and Flow segments. [`src/eval.rs`](src/eval.rs) evaluates keys at a time, so
seeking does not depend on prior ticks. Arithmetic uses deterministic engine
math. Exact author input is `og api show file:timeline`; there is no author
text parser or canonical text intermediary.
