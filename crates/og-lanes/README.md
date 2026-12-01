# og-lanes

Data-parallel engine work whose results apply in input order, so hashes and
replays match serial runs. Natively a rayon pool sized by `OG_LANES` (unset:
cores up to 8; `off`, `0`, `1`: serial); on the web shared-memory Workers when
the page is isolated. Each call names a site, reported by `dump_lanes`.
[Web export](../../docs/web-export.md#lanes) covers delivery.
