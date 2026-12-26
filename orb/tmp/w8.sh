cd /home/user/workspace/repo; . .agents/environment; : > /tmp/w8.log
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo "gen $?" >> /tmp/w8.log
r() { bash /tmp/fast.sh "$@"; echo "== $*" >> /tmp/w8.log; grep -E "test result|panicked|^error|FAILED" -A5 /tmp/sh.log >> /tmp/w8.log; }
r cargo test --release -p og-env --lib river
r cargo test --release -p og-worldgen --lib --tests
r cargo test --release -p og-generation
r cargo test --release -p og-render --lib -- water fluid
r cargo test --release -p og-cook -- terrain water river
r cargo test --release -p og-runtime --lib -- water terrain
echo W8DONE >> /tmp/w8.log
