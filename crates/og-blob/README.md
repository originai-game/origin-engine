# og-blob

The `.ogb` container: a 56-byte header, section table and name pool, all
little-endian. `BlobWriter` writes it deterministically; `Blob::open` checks
the type hash and cook stamp. Asset schemas belong to
[og-bundle](../og-bundle/README.md).
