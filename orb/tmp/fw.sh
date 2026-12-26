cd /home/user/workspace/repo; . .agents/environment
LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fw /tmp/og-fw /tmp/w-fw.node /tmp/runs-fallw.sh
bash /tmp/rtx/stage2.sh fs /tmp/og-fw /tmp/w-fw.node /tmp/runs-shots.sh
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run
cp $(grep -oE 'target/release/deps/og_render-[0-9a-f]+' /tmp/sh.log | tail -1) /tmp/libtest-fw
echo FWDONE
