# og-host-c

The C ABI host: every IDL binding as an `extern "C"` entry
([`include/og_host.h`](include/og_host.h)) for a native shell that embeds its
own JavaScript engine. [`hermes/shell.cpp`](hermes/shell.cpp) is the Hermes
desktop shell; the `window` feature (default) adds a winit window, audio and
gamepads (Linux needs `libudev-dev`). Saves go to the player's data directory
(`OG_DATA_DIR` overrides) unless the package bundles a store provider
(`package.ts --provider`, `--provider-lib`).

## A desktop package

Hermes is built from the tag in [`third_party/hermes`](../../third_party/hermes/README.md)
with its `detach-array-buffer.patch` applied.

```sh
cargo build --release -p og-host-c
(cd packages/engine && bun src/hermes/package.ts ../../showcase/the-last-light /tmp/pkg \
  --hermes hermes --hermes-build hermes/build)
/tmp/pkg/the-last-light/the-last-light  # macOS: open /tmp/pkg/the-last-light.app
```

`OG_SHELL_FRAMES=<n>` exits after n frames printing frame times;
`OG_SHELL_CAPTURE=<file.png>` writes the last frame. On Windows build Hermes in
vcvars64 with `/utf-8` C/C++ flags and LLVM `clang++` on PATH.
