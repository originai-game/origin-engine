export OG_BIN=/tmp/fl/og-w OG_NATIVE_ADDON=/tmp/fl/w.node; cd /home/user/workspace/repo; . .agents/environment; cd packages/engine
for t in "" "--tier compat"; do timeout 900 bun tests/web/playtest-frames.ts --project ../../../../tmp/fl/lab-w3 --playtest tests/sea.og.ts --out /tmp/fl/chrome $t; echo "EXIT $?"; done
echo d > /tmp/fl/chromedone0
