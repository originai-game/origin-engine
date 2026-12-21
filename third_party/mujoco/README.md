# MuJoCo headers

The public C headers of Google DeepMind's MuJoCo 3.11.0 (Apache-2.0,
`LICENSE`), unchanged: `include/mujoco/*.h` from the release
`mujoco-3.11.0-linux-x86_64.tar.gz` (sha256
`681a9353b296a06682e9e757d6d21ab7a0a5a5bdb218a1c05cb9a38536817c79`),
without its `experimental/` and `render/` directories. 3.11.0 is the version
mjlab 1.6.1 trains policies on.

`crates/og-mujoco` compiles its accessors against these headers and opens
the library itself at run time (`scripts/mujoco.sh` fetches it), so the
engine builds without MuJoCo and runs a body only where the library is.
