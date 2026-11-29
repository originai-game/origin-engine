# og-cook

The offline asset pipeline used by `og cook`. It evaluates checked author
TypeScript into schema-checked `OGAV\x01` binary IR and cooks native values
directly into `.ogb` blobs, without a text intermediary.

`cooked/bundle.ogb` is the binary runtime manifest. Incremental metadata and
reports use `.og/cook/*.ogb`, except the platform-facing look report at
`.og/cook/look.json`, which remains JSON for knowledge's `readLook` adapter.
Content hashes, dependencies and cook identities invalidate affected outputs.
Raw sources are not changed by conformance.

- [`src/cook/`](src/cook/): discovery, source capture, validation and importers.
- [`src/cook/systems/look.rs`](src/cook/systems/look.rs): look resolution and platform report.
- [`src/lib.rs`](src/lib.rs): `cook_project`, options, reports and re-exported loaders.

`cook` enables importers/encoders; `basis` enables texture encoding and
`transcode` native loader transcoding. Runtime formats/loaders belong to
[og-bundle](../og-bundle/README.md), the container to [og-blob](../og-blob/README.md).
The current author contract is in the generated `file:*` API and
[design](../../docs/design.md#25-scenes-and-assets), not a separate text grammar.
