until grep -q LIGHTDONE /tmp/lightchk.log; do sleep 3; done
cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship7.log 2>&1
git checkout -q --detach water-light-2; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y6; cp target/release/libog_host_node.so /tmp/w-y6.node
bash /tmp/rtx/stage2.sh wy6 /tmp/og-y6 /tmp/w-y6.node /tmp/runs-y-ws.sh; rm -rf /tmp/rtx/wy6
printf '%s\n' 'deadline=$(( $(date +%%s) + 600 ))' > /dev/null
echo "run still '' \"3.0:screenshot:t3.png;4.0:quit\"
run banks '' \"7.5:screenshot:a2.png;12.9:screenshot:a3.png;13.6:screenshot:b1.png;14.6:screenshot:b2.png;15.6:screenshot:b3.png;15.7:quit\"" > /tmp/runs-6-fw.sh
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy6 /tmp/og-y6 /tmp/w-y6.node /tmp/runs-6-fw.sh; rm -rf /tmp/rtx/fy6
rm -f /tmp/og-y5 /tmp/w-y5.node
bash /tmp/fast.sh cargo test --release -p og-render --test tests --no-run; T=$(grep -oE 'target/release/[^)]*' /tmp/sh.log | tail -1); mkdir -p /tmp/rtx/lt6; cp "$T" /tmp/rtx/lt6/bank; strip /tmp/rtx/lt6/bank
printf '%s\n' '#!/bin/bash' 'out="$GPU_JOB_OUTPUT_DIR"; exec >"$out/job.log" 2>&1' 'export XDG_RUNTIME_DIR=/tmp; nvidia-smi' 'timeout 300 ./bank water_light --include-ignored; echo "exit light $?"' 'timeout 300 ./bank fluid_over_water --include-ignored; echo "exit over $?"' 'exit 0' > /tmp/rtx/lt6/job.sh; chmod +x /tmp/rtx/lt6/job.sh; tar czf /tmp/rtx/lt6.tar.gz -C /tmp/rtx/lt6 .
/tmp/rtx/lt6/bank --list 2>/dev/null | grep -E "water_light|fluid_over" 
ls -la /tmp/rtx/{wy6,fy6,lt6}.tar.gz; git switch -q water-falls-land; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo SHIP7DONE
