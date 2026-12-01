# og-cook

The asset pipeline behind `og cook`: checked author TypeScript evaluates to
`OGAV\x01` binary IR and cooks into `.ogb` blobs and `cooked/bundle.ogb`.
Content hashes invalidate outputs; raw sources are never changed.
`.og/cook/look.json` is the one JSON report, for knowledge's `readLook`.
Entry point: `cook_project` in [`src/lib.rs`](src/lib.rs). Loaders live in
[og-bundle](../og-bundle/README.md).
