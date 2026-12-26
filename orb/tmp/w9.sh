cd /home/user/workspace/repo; . .agents/environment
bash /tmp/w8.sh; bash /tmp/fast.sh cargo test --release -p og-render --test tests -- shaders; cp /tmp/sh.log /tmp/shaders.log
bash /tmp/chk.sh
cp /tmp/keep-og /tmp/og-t; (cd packages/engine && OG_BIN=/tmp/og-y3 OG_RENDERER=none OG_NATIVE_ADDON=/tmp/w-y3.node bun test tests/basin.test.ts) > /tmp/basin.log 2>&1; echo "basin $?" >> /tmp/check.log; rm /tmp/og-t; echo W9DONE >> /tmp/check.log
