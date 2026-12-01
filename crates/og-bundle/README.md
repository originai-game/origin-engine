# og-bundle

Cooked asset schemas and runtime loaders: hosts read `cooked/bundle.ogb` and
its blobs through `Bundle` ([`src/runtime/`](src/runtime/)) without depending
on the cook. `transcode` enables native Basis transcoding. The container is
[og-blob](../og-blob/README.md).
