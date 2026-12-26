cd /home/user/workspace/repo; . .agents/environment
S=/home/user/workspace/repo/crates/og-env
mkdir -p $S/examples /tmp/river-main/crates/og-env/examples
[ -f $S/tests/scratch_dump.rs ] && { sed 's/#\[test\]//; s/^fn dump()/fn main()/' $S/tests/scratch_dump.rs > $S/examples/scratch_dump.rs; rm -r $S/tests; rm -rf /tmp/river-main/crates/og-env/tests; }
grep -v "// NEW" $S/examples/scratch_dump.rs > /tmp/river-main/crates/og-env/examples/scratch_dump.rs
R="cargo rustc --release -p og-env --example scratch_dump"
grep -q '^autoexamples' $S/Cargo.toml && echo AUTOEX
cargo run --release -p og-env --example scratch_dump > /tmp/dump-new.log 2>&1
if [ "$1" != new ]; then cd /tmp/river-main && cargo run --release -p og-env --example scratch_dump > /tmp/dump-main.log 2>&1; fi
echo DONE
