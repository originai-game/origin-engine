# og-lanes

Data-parallel engine work with results applied in input order. The world and
TypeScript systems stay on one engine thread; lanes do not change world hashes
or replay results. [`src/lib.rs`](src/lib.rs) defines helpers, sites, grains,
pool selection, panic reporting and the browser relay/latch implementation.

Native runs use a rayon pool selected by `OG_LANES` (unset: cores up to eight;
`off`, `0` or `1`: serial). The isolated lanes wasm uses shared-memory Workers;
single-threaded wasm executes helpers serially. Libraries that use rayon run
through `install`, `install_from` or `serial`, never an unbounded global pool.

Each call names its site. `dump_lanes` reports where work split and the item
counts. Panics wake the waiting engine thread with site/tick context rather
than leaving it blocked on a dead Worker. [Web export](../../docs/web-export.md#lanes)
owns isolation and delivery; thresholds and their measurement reasons stay in source.
