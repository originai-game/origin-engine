until grep -q SHIP8DONE /tmp/ship8.log; do sleep 3; done
cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship9.log 2>&1
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run; tail -2 /tmp/sh.log
mkdir -p /tmp/rtx/ft8; cp "$(grep -oE 'target/release/[^)]*' /tmp/sh.log | tail -1)" /tmp/rtx/ft8/bank; strip /tmp/rtx/ft8/bank; tar xzOf /tmp/rtx/ft4.tar.gz ./job.sh > /tmp/rtx/ft8/job.sh; chmod +x /tmp/rtx/ft8/job.sh; tar czf /tmp/rtx/ft8.tar.gz -C /tmp/rtx/ft8 .
echo FT8
git checkout -q --detach water-light-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y7; cp target/release/libog_host_node.so /tmp/w-y7.node
bash /tmp/rtx/stage2.sh wy7 /tmp/og-y7 /tmp/w-y7.node /tmp/runs-y-ws.sh; rm -rf /tmp/rtx/wy7
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy7 /tmp/og-y7 /tmp/w-y7.node /tmp/runs-9-fw.sh; rm -rf /tmp/rtx/fy7
rm -f /tmp/og-y5 /tmp/w-y5.node
bash /tmp/fast.sh cargo test --release -p og-render --test tests --no-run; T=$(grep -oE 'target/release/[^)]*' /tmp/sh.log | tail -1); mkdir -p /tmp/rtx/lt7; cp "$T" /tmp/rtx/lt7/bank; strip /tmp/rtx/lt7/bank
printf '%s\n' '#!/bin/bash' 'out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1' 'export XDG_RUNTIME_DIR=/tmp; nvidia-smi' 'timeout 300 ./bank water_light --include-ignored; echo "exit light $?"' 'timeout 300 ./bank fluid_over_water --include-ignored; echo "exit over $?"' 'exit 0' > /tmp/rtx/lt7/job.sh; chmod +x /tmp/rtx/lt7/job.sh; tar czf /tmp/rtx/lt7.tar.gz -C /tmp/rtx/lt7 .
/tmp/rtx/lt7/bank --list 2>/dev/null | grep -E "water_light|fluid_over" 
ls -la /tmp/rtx/{ft8,wy7,fy7,lt7}.tar.gz; git switch -q water-falls-edge; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo SHIP9DONE
bash /tmp/chk.sh; tail -2 /tmp/check.log; echo CHK
