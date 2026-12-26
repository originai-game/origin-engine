while ! grep -q ALLDONE /tmp/t3.log; do sleep 2; done
cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship2.log 2>&1
python3 -I /tmp/diag.py
cargo build --release -p og-cli -p og-host-node || { echo "EXIT build failed"; git checkout -q crates/og-env/src/river.rs; exit 1; }
git diff --stat | cat
cp target/release/og /tmp/og-fw; cp target/release/libog_host_node.so /tmp/w-fw.node; git checkout -q crates/og-env/src/river.rs; sync
bash /tmp/rtx/stage2.sh ws /tmp/og-fw /tmp/w-fw.node /tmp/runs-final.sh; echo PACKED ws
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fw /tmp/og-fw /tmp/w-fw.node /tmp/runs-fwt.sh; echo PACKED fw
cd /tmp/fallw; WF_FLOW=1 OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-fw.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine timeout 1200 /tmp/og-fw run . --no-check --headless --seed 5381 --commands "60:quit" --json > /tmp/wfd/flow.json 2> /tmp/wfd/flow.err; echo EXIT flow $?
bash /tmp/rtx/tools/vid.sh fw /tmp/runs-fwt.sh; echo SHIPDONE
