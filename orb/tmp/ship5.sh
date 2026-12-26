cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship5.log 2>&1
git switch -q water-falls-land; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo gen $?
bash /tmp/fast.sh cargo build --release -p og-cli -p og-host-node; tail -1 /tmp/sh.log
cp target/release/og /tmp/og-y4; cp target/release/libog_host_node.so /tmp/w-y4.node
bash /tmp/rtx/stage2.sh wy4 /tmp/og-y4 /tmp/w-y4.node /tmp/runs-y-ws.sh; rm -rf /tmp/rtx/wy4
NOCHECK=--no-check LAB=/tmp/fallw bash /tmp/rtx/stage2.sh fy4 /tmp/og-y4 /tmp/w-y4.node /tmp/runs-y-shots.sh
cp /tmp/og-y4 /tmp/og-b; cp /tmp/w-y4.node /tmp/w-b.node
bash /tmp/rtx/tools/vid.sh fy4 /tmp/runs-y-fw.sh
(cd packages/engine && OG_BIN=/tmp/og-b OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-b.node bun test tests/basin.test.ts) > /tmp/basin.log 2>&1; echo "basin $?"; echo PACKED
sed 's/waters-old/&/' /tmp/build2.sh > /dev/null
bash /tmp/build2.sh water-light-2 waters-new; tail -2 /tmp/sh.log
bash /tmp/build2.sh water-light-2~1 waters-four; tail -2 /tmp/sh.log
bash /tmp/build2.sh water-light-2~2 waters-mid; tail -2 /tmp/sh.log
bash /tmp/build2.sh water-falls-land waters-old; tail -2 /tmp/sh.log
bash /tmp/water-optics/pk.sh w6; echo PACKW
bash /tmp/w8.sh; bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders; tail -3 /tmp/sh.log
bash /tmp/chk.sh; tail -1 /tmp/check.log
for c in 4 3 2 1; do git checkout -q water-falls-land~$c; echo "== $(git log --oneline -1)"; cargo clippy --workspace --all-targets -- -D warnings 2>&1 | grep -E "^error|Finished" -A6 | head -20; done
git switch -q water-falls-land; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; echo SHIP5DONE
