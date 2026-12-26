cd /home/user/workspace/repo; . .agents/environment
cargo test --release -p og-env --lib --no-run > /tmp/cut-build.log 2>&1; grep -E "^error" -A12 /tmp/cut-build.log | head -90
T=$(sed -n 's/.*Executable.*(\(.*\))/\1/p' /tmp/cut-build.log); [ -x "$T" ] || exit 0
timeout 50 $T river:: --skip scratch --test-threads 1 > /tmp/cut-tests.log 2>&1; grep -E "^test |panicked|^assertion|test result" /tmp/cut-tests.log | cut -c1-200
timeout 300 $T scratch_angles --nocapture --test-threads 1 > /tmp/cut-angles.log 2>&1; grep -E "ANGLE|LEVELS|panicked|test result" -A2 /tmp/cut-angles.log | cut -c1-420
