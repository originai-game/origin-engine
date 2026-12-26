cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done6; exec > /tmp/fl/b6.log 2>&1
lib() { bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; tail -1 /tmp/sh.log; cp $(grep Executable /tmp/sh.log | tail -1 | sed 's/.*(\(.*\))/\1/') $1; }
git checkout -q --detach water-bed-foam; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; lib /tmp/fl/bank-new
git checkout -q water-lamps-3 -- crates/og-render-data; lib /tmp/fl/bank-old; git checkout -q -f --detach water-bed-foam
ONLYX='--example tank' COPY=tank bash /tmp/tank/build.sh water-bed-foam n; tail -1 /tmp/sh.log
git checkout -q --detach water-lamps-3; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
python3 /tmp/fl/diag.py $PWD && bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node && cp target/release/og /tmp/fl/og && cp target/release/libog_host_node.so /tmp/fl/w.node; tail -1 /tmp/sh.log
bash /tmp/rtx/stage2.sh fl1 /tmp/fl/og /tmp/fl/w.node /tmp/fl/fla.sh | tail -2; rm -rf /tmp/rtx/fl1; git checkout -q -- crates; git status --short; echo DONE > /tmp/fl/done6
