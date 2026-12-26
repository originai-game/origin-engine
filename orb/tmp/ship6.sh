cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship6.log 2>&1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y5; cp target/release/libog_host_node.so /tmp/w-y5.node; rm -f /tmp/og-y4 /tmp/w-y4.node
bash /tmp/rtx/stage2.sh wy5 /tmp/og-y5 /tmp/w-y5.node /tmp/runs-y-ws.sh; rm -rf /tmp/rtx/wy5
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy5 /tmp/og-y5 /tmp/w-y5.node /tmp/runs-z-shots.sh
cp /tmp/og-y5 /tmp/og-b; cp /tmp/w-y5.node /tmp/w-b.node
bash /tmp/rtx/tools/vid.sh fy5 /tmp/runs-z-fw.sh
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; tail -2 /tmp/sh.log
mkdir -p /tmp/rtx/ft4; cp "$(grep -oE 'target/release/[^)]*' /tmp/sh.log | tail -1)" /tmp/rtx/ft4/bank; strip /tmp/rtx/ft4/bank; cp /tmp/rtx/ft3/job.sh /tmp/rtx/ft4/; tar czf /tmp/rtx/ft4.tar.gz -C /tmp/rtx/ft4 .
ls -la /tmp/rtx/{wy5,fy5v,ft4}.tar.gz; echo PACKED
(cd packages/engine && OG_BIN=/tmp/og-b OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-b.node bun test tests/basin.test.ts) > /tmp/basin.log 2>&1; echo "basin $?"
bash /tmp/w8.sh; bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders; tail -3 /tmp/sh.log
bash /tmp/chk.sh; tail -2 /tmp/check.log; echo SHIP6DONE
