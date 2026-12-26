cd /tmp/fl/lab-u; . /home/user/workspace/repo/.agents/environment; rm -f /tmp/fl/prd
sed -i '/^export const views={/r /tmp/fl/probe.ts' src/valley.ts
OG_NATIVE_ADDON=/tmp/fl/sh.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none timeout 400 /tmp/fl/og-sh run . --no-check --headless --seed 5381 --commands "3:probe;3.1:quit" --json > /tmp/fl/pr.log 2>&1; cp /tmp/fl/valley.bak src/valley.ts; echo d > /tmp/fl/prd
