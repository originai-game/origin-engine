# og-blob

The `.ogb` container used by cook and runtime loaders. It owns byte layout and
validation, not asset semantics. All integers are little-endian.

[`src/lib.rs`](src/lib.rs) defines the 56-byte header, section table, name pool,
alignment limits and `BlobError`. `BlobWriter` deterministically writes named
raw sections or typed rows; `Blob::parse` validates structure and borrows the
bytes. `Blob::open` additionally checks the expected type hash and cook stamp.
A mismatch reports the path and expected/actual values; re-cook stale output.

Aligned payloads can be viewed in place; loaders must respect lifetime and
alignment rather than casting arbitrary file bytes. `AlignedBytes` supplies an
aligned allocation. [`src/refs.rs`](src/refs.rs) owns pooled string/slice refs.
Asset schemas and loaders belong to [og-bundle](../og-bundle/README.md).
