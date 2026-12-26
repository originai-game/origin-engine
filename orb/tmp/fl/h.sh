# h.sh <lab> <commands>: run headless without a GPU; its console lines
cd /tmp/fl/$1; . /home/user/workspace/repo/.agents/environment; export OG_NATIVE_ADDON=${ADDON:-/tmp/fl/sh.node} OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none
timeout ${T:-55} ${OG:-/tmp/fl/og-sh} run . --no-check --headless --seed 5381 --commands "$2" --json 2>&1 | grep -oE "(BENCH|LEVEL) .{0,200}|[Ee]rror.{0,300}" | head -40
